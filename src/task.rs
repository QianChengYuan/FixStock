use crate::db::SqlitePool;
use crate::domain::*;
use crate::error::{AppError, Result};
use crate::service;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};

#[derive(Clone, Debug)]
pub enum Task {
    Login {
        username: String,
        password: String,
    },
    LoadModels,
    ListParts {
        keyword: String,
    },
    SavePart {
        auth: AuthContext,
        draft: PartDraft,
        part_id: Option<String>,
    },
    ListRepairs {
        auth: AuthContext,
        keyword: String,
        status: Option<RepairStatus>,
    },
    CreateRepair {
        auth: AuthContext,
        draft: RepairDraft,
    },
    StartInspect {
        auth: AuthContext,
        id: String,
    },
    SetQuote {
        auth: AuthContext,
        id: String,
        items: Vec<QuoteItem>,
    },
    ConfirmQuote {
        auth: AuthContext,
        id: String,
    },
    Consume {
        auth: AuthContext,
        id: String,
        items: Vec<ConsumeItem>,
    },
    ReturnParts {
        auth: AuthContext,
        id: String,
        items: Vec<ReturnItem>,
    },
    Finish {
        auth: AuthContext,
        id: String,
        final_fee: Cents,
    },
    AddDeposit {
        auth: AuthContext,
        id: String,
        amount: Cents,
        method: PaymentMethod,
    },
    Pay {
        auth: AuthContext,
        id: String,
        amount: Cents,
        method: PaymentMethod,
    },
    Refund {
        auth: AuthContext,
        id: String,
        amount: Cents,
        method: PaymentMethod,
    },
    CancelRepair {
        auth: AuthContext,
        id: String,
        reason: String,
    },
    RepairDetail {
        auth: AuthContext,
        id: String,
    },
    PurchaseList {
        auth: AuthContext,
    },
    CreatePurchase {
        auth: AuthContext,
        supplier: String,
        lines: Vec<ReceiveLine>,
    },
    ReceivePurchase {
        auth: AuthContext,
        id: String,
        lines: Vec<ReceiveLine>,
    },
    ReturnPurchase {
        auth: AuthContext,
        id: String,
        lines: Vec<ReceiveLine>,
    },
    SaleList {
        auth: AuthContext,
    },
    CreateSale {
        auth: AuthContext,
        items: Vec<SaleItem>,
        method: PaymentMethod,
        paid: Cents,
        customer_id: Option<String>,
    },
    RepayCredit {
        auth: AuthContext,
        id: String,
        amount: Cents,
        method: PaymentMethod,
    },
    ReturnSale {
        auth: AuthContext,
        id: String,
        lines: Vec<(String, i64)>,
        method: PaymentMethod,
    },
    VoidSale {
        auth: AuthContext,
        id: String,
    },
    Customers {
        auth: AuthContext,
        keyword: String,
    },
    CreateCustomer {
        auth: AuthContext,
        name: String,
        phone: String,
    },
    Dashboard {
        auth: AuthContext,
    },
    Reports {
        auth: AuthContext,
    },
    Backup {
        auth: AuthContext,
    },
}

#[derive(Debug)]
pub enum ResultData {
    LoggedIn(AuthContext),
    Models(Vec<Model>),
    Parts(Vec<PartRow>),
    Repairs(Vec<RepairRow>),
    RepairDetail(RepairDetail),
    Purchases(Vec<PurchaseRow>),
    Sales(Vec<SaleRow>),
    Customers(Vec<CustomerRow>),
    Dashboard(DashboardData),
    Reports(ReportData),
    Text(String),
    Unit,
}

#[derive(Debug)]
pub struct TaskResult {
    pub id: u64,
    pub result: std::result::Result<ResultData, String>,
}

pub struct Backend {
    tx: Sender<(u64, Task)>,
    rx: Receiver<TaskResult>,
    next: AtomicU64,
}

impl Backend {
    pub fn send(&self, task: Task) -> Result<()> {
        let id = self.next.fetch_add(1, Ordering::SeqCst);
        self.tx
            .send((id, task))
            .map_err(|e| AppError::msg(e.to_string()))?;
        Ok(())
    }
    pub fn try_recv(&self) -> std::result::Result<TaskResult, mpsc::TryRecvError> {
        self.rx.try_recv()
    }
}

pub fn spawn_backend(pool: SqlitePool, ctx: egui::Context) -> Backend {
    let (task_tx, task_rx) = mpsc::channel::<(u64, Task)>();
    let (res_tx, res_rx) = mpsc::channel::<TaskResult>();
    std::thread::spawn(move || {
        while let Ok((id, task)) = task_rx.recv() {
            let result = handle(&pool, task).map_err(|e| e.to_string());
            if res_tx.send(TaskResult { id, result }).is_ok() {
                ctx.request_repaint();
            }
        }
    });
    Backend {
        tx: task_tx,
        rx: res_rx,
        next: AtomicU64::new(1),
    }
}

fn handle(pool: &SqlitePool, task: Task) -> Result<ResultData> {
    let data = match task {
        Task::Login { username, password } => {
            ResultData::LoggedIn(service::login(pool, &username, &password)?)
        }
        Task::LoadModels => ResultData::Models(service::list_models(pool)?),
        Task::ListParts { keyword } => ResultData::Parts(service::list_parts(pool, &keyword)?),
        Task::SavePart {
            auth,
            draft,
            part_id,
        } => {
            service::save_part(pool, &auth, &draft, part_id.as_deref())?;
            ResultData::Unit
        }
        Task::ListRepairs {
            auth,
            keyword,
            status,
        } => ResultData::Repairs(service::list_repairs(pool, &auth, &keyword, status)?),
        Task::CreateRepair { auth, draft } => {
            service::create_repair(pool, &auth, &draft)?;
            ResultData::Unit
        }
        Task::StartInspect { auth, id } => {
            service::start_inspect(pool, &auth, &id)?;
            ResultData::Unit
        }
        Task::SetQuote { auth, id, items } => {
            service::set_quote(pool, &auth, &id, &items)?;
            ResultData::Unit
        }
        Task::ConfirmQuote { auth, id } => {
            service::confirm_quote(pool, &auth, &id)?;
            ResultData::Unit
        }
        Task::Consume { auth, id, items } => {
            service::consume_parts(pool, &auth, &id, &items)?;
            ResultData::Unit
        }
        Task::ReturnParts { auth, id, items } => {
            service::return_parts(pool, &auth, &id, &items)?;
            ResultData::Unit
        }
        Task::Finish {
            auth,
            id,
            final_fee,
        } => {
            service::finish_repair(pool, &auth, &id, final_fee)?;
            ResultData::Unit
        }
        Task::AddDeposit {
            auth,
            id,
            amount,
            method,
        } => {
            service::add_deposit(pool, &auth, &id, amount, method)?;
            ResultData::Unit
        }
        Task::Pay {
            auth,
            id,
            amount,
            method,
        } => {
            service::pay_repair(pool, &auth, &id, amount, method)?;
            ResultData::Unit
        }
        Task::Refund {
            auth,
            id,
            amount,
            method,
        } => {
            service::refund_repair(pool, &auth, &id, amount, method)?;
            ResultData::Unit
        }
        Task::CancelRepair { auth, id, reason } => {
            service::cancel_repair(pool, &auth, &id, &reason)?;
            ResultData::Unit
        }
        Task::RepairDetail { auth, id } => {
            ResultData::RepairDetail(service::repair_detail(pool, &auth, &id)?)
        }
        Task::PurchaseList { auth } => ResultData::Purchases(service::list_purchases(pool, &auth)?),
        Task::CreatePurchase {
            auth,
            supplier,
            lines,
        } => {
            service::create_purchase(pool, &auth, &supplier, &lines)?;
            ResultData::Unit
        }
        Task::ReceivePurchase { auth, id, lines } => {
            service::receive_purchase(pool, &auth, &id, &lines)?;
            ResultData::Unit
        }
        Task::ReturnPurchase { auth, id, lines } => {
            service::return_purchase(pool, &auth, &id, &lines)?;
            ResultData::Unit
        }
        Task::SaleList { auth } => ResultData::Sales(service::list_sales(pool, &auth)?),
        Task::CreateSale {
            auth,
            items,
            method,
            paid,
            customer_id,
        } => {
            service::create_sale(pool, &auth, &items, method, paid, customer_id.as_deref())?;
            ResultData::Unit
        }
        Task::RepayCredit {
            auth,
            id,
            amount,
            method,
        } => {
            service::repay_credit(pool, &auth, &id, amount, method)?;
            ResultData::Unit
        }
        Task::ReturnSale {
            auth,
            id,
            lines,
            method,
        } => {
            service::return_sale(pool, &auth, &id, &lines, method)?;
            ResultData::Unit
        }
        Task::VoidSale { auth, id } => {
            service::void_sale(pool, &auth, &id)?;
            ResultData::Unit
        }
        Task::Customers { auth, keyword } => {
            let _ = auth;
            ResultData::Customers(service::list_customers(pool, &keyword)?)
        }
        Task::CreateCustomer { auth, name, phone } => {
            service::create_customer(pool, &auth, &name, &phone)?;
            ResultData::Unit
        }
        Task::Dashboard { auth } => ResultData::Dashboard(service::dashboard(pool, &auth)?),
        Task::Reports { auth } => ResultData::Reports(service::reports(pool, &auth)?),
        Task::Backup { auth } => {
            auth.require(Permission::Backup)?;
            ResultData::Text(service::backup_now(pool)?)
        }
    };
    Ok(data)
}
