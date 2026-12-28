use crate::db::SqlitePool;
use crate::domain::*;
use crate::error::Result;
use crate::service;

#[derive(Clone, Debug)]
pub enum Task {
    Login {
        username: String,
        password: String,
    },
    LoadModels,
    EnsureModel {
        name: String,
    },
    ListSuppliers,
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
        line_discounts: Vec<Cents>,
        order_discount: Cents,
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
    ReplaceConsume {
        auth: AuthContext,
        id: String,
        usage_id: String,
        item: ConsumeItem,
    },
    Finish {
        auth: AuthContext,
        id: String,
        final_fee: Cents,
    },
    PickupRepair {
        auth: AuthContext,
        id: String,
    },
    AddDeposit {
        auth: AuthContext,
        id: String,
        amount: Cents,
        method: PaymentMethod,
    },
    AddDepositMixed {
        auth: AuthContext,
        id: String,
        payments: Vec<(PaymentMethod, Cents)>,
    },
    Pay {
        auth: AuthContext,
        id: String,
        amount: Cents,
        method: PaymentMethod,
    },
    PayMixed {
        auth: AuthContext,
        id: String,
        payments: Vec<(PaymentMethod, Cents)>,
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
    AddRepairAttachment {
        auth: AuthContext,
        id: String,
        stage: AttachmentStage,
        file_name: String,
        bytes: Vec<u8>,
        note: String,
    },
    DeleteRepairAttachment {
        auth: AuthContext,
        id: String,
        attachment_id: String,
    },
    PreviewRepairAttachment {
        auth: AuthContext,
        id: String,
        attachment_id: String,
    },
    AddManualRepairLog {
        auth: AuthContext,
        id: String,
        content: String,
    },
    VoidRepairEvent {
        auth: AuthContext,
        id: String,
        event_id: String,
    },
    SaveRepairInspection {
        auth: AuthContext,
        id: String,
        items: Vec<InspectionItemInput>,
        remark: String,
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
        discount: Cents,
        customer_id: Option<String>,
    },
    CreateSaleMixed {
        auth: AuthContext,
        items: Vec<SaleItem>,
        payments: Vec<(PaymentMethod, Cents)>,
        discount: Cents,
        customer_id: Option<String>,
    },
    RepayCredit {
        auth: AuthContext,
        id: String,
        amount: Cents,
        method: PaymentMethod,
    },
    RepayCreditMixed {
        auth: AuthContext,
        id: String,
        payments: Vec<(PaymentMethod, Cents)>,
    },
    ReturnSale {
        auth: AuthContext,
        id: String,
        lines: Vec<(String, i64)>,
        method: PaymentMethod,
    },
    ReturnSaleAuto {
        auth: AuthContext,
        id: String,
        lines: Vec<(String, i64)>,
    },
    ShiftCurrent,
    OpenShift {
        auth: AuthContext,
        opening_cash: Cents,
    },
    CloseShift {
        auth: AuthContext,
        counted_cash: Cents,
        note: String,
    },
    ShiftList,
    PayPurchase {
        auth: AuthContext,
        order_id: String,
        amount: Cents,
        method: PaymentMethod,
        note: String,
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
        draft: CustomerDraft,
    },
    UpdateCustomer {
        auth: AuthContext,
        id: String,
        draft: CustomerDraft,
    },
    DeleteCustomer {
        auth: AuthContext,
        id: String,
    },
    SaveSupplier {
        auth: AuthContext,
        draft: SupplierDraft,
        supplier_id: Option<String>,
    },
    DeleteSupplier {
        auth: AuthContext,
        id: String,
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
    PrintDocument {
        auth: AuthContext,
        document: PrintDocument,
    },
    LoadDemoData {
        auth: AuthContext,
    },
    ClearBusinessData {
        auth: AuthContext,
        scope: ClearDataScope,
    },
    MigrateDataDir {
        auth: AuthContext,
        dir: String,
    },
    ChangePassword {
        auth: AuthContext,
        old_password: String,
        new_password: String,
    },
    ListUsers {
        auth: AuthContext,
    },
    SaveUser {
        auth: AuthContext,
        user_id: Option<String>,
        draft: UserDraft,
    },
    LoadSettings,
    SaveSettings {
        auth: AuthContext,
        settings: StoreSettings,
    },
    ListMoves {
        auth: AuthContext,
        part_id: Option<String>,
        keyword: String,
    },
    AdjustStock {
        auth: AuthContext,
        part_id: String,
        delta: i64,
        reason: String,
    },
    ScrapStock {
        auth: AuthContext,
        part_id: String,
        qty: i64,
        reason: String,
    },
    ReverseMove {
        auth: AuthContext,
        move_id: String,
        reason: String,
    },
    CreateStocktake {
        auth: AuthContext,
    },
    ConfirmStocktake {
        auth: AuthContext,
        stocktake_id: String,
        actuals: Vec<(String, i64)>,
    },
    CancelStocktake {
        auth: AuthContext,
        stocktake_id: String,
    },
    ListStocktakes {
        auth: AuthContext,
    },
    StocktakeDetail {
        auth: AuthContext,
        stocktake_id: String,
    },
    UpdateFault {
        auth: AuthContext,
        id: String,
        fault_desc: String,
    },
    MarkUnrepairable {
        auth: AuthContext,
        id: String,
        reason: String,
    },
    MarkOutsourced {
        auth: AuthContext,
        id: String,
        note: String,
    },
    ResumeRepair {
        auth: AuthContext,
        id: String,
    },
    ReopenRepair {
        auth: AuthContext,
        id: String,
    },
    PurchaseDetail {
        auth: AuthContext,
        id: String,
    },
    CancelPurchase {
        auth: AuthContext,
        id: String,
    },
    SaleDetail {
        auth: AuthContext,
        id: String,
    },
    ExportReport {
        auth: AuthContext,
    },
    ListDictionaries,
    AddDictionaryItem {
        auth: AuthContext,
        section: usize,
        name: String,
        value: String,
        category_id: String,
    },
    UpdateDictionaryItem {
        auth: AuthContext,
        section: usize,
        id: String,
        name: String,
        value: String,
        category_id: String,
    },
    DeleteDictionaryItem {
        auth: AuthContext,
        section: usize,
        id: String,
    },
    ListIncomeExpenses {
        auth: AuthContext,
    },
    CreateIncomeExpense {
        auth: AuthContext,
        kind: String,
        item_id: String,
        amount: Cents,
        method_id: String,
        store_id: String,
        remarks: String,
    },
    ListRecycleOrders {
        auth: AuthContext,
    },
    CreateRecycleOrder {
        auth: AuthContext,
        customer_name: String,
        phone: String,
        serial_number: String,
        part_id: String,
        qty: i64,
        price: Cents,
        method_id: String,
        store_id: String,
        remarks: String,
    },
    VoidRecycleOrder {
        auth: AuthContext,
        recycle_id: String,
        reason: String,
    },
}

#[derive(Debug)]
pub enum ResultData {
    LoggedIn(AuthContext),
    Models(Vec<Model>),
    Suppliers(Vec<SupplierRow>),
    Parts(Vec<PartRow>),
    Repairs(Vec<RepairRow>),
    RepairDetail(RepairDetail),
    Purchases(Vec<PurchaseRow>),
    Sales(Vec<SaleRow>),
    Customers(Vec<CustomerRow>),
    Dashboard(DashboardData),
    Reports(ReportData),
    Users(Vec<UserRow>),
    Settings(StoreSettings),
    Moves(Vec<StockMoveRow>),
    Stocktakes(Vec<StocktakeRow>),
    StocktakeItems(String, Vec<StocktakeItemRow>),
    PurchaseDetail(PurchaseDetail),
    SaleDetail(SaleDetail),
    AttachmentPreview(AttachmentPreview),
    Dictionaries(Dictionaries),
    Expenses(Vec<IncomeExpenseRow>),
    Recycles(Vec<RecycleRow>),
    DataReset(String),
    PrintPreview(PrintReady),
    Shift(Option<ShiftSummary>),
    Shifts(Vec<ShiftSummary>),
    ShiftClosed(ShiftSummary),
    Text(String),
    Unit,
}

#[derive(Debug)]
pub struct TaskResult {
    pub id: u64,
    pub result: std::result::Result<ResultData, String>,
}

pub struct Backend {
    pool: SqlitePool,
}

impl Backend {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    /// 本地 SQLite 操作很快，同步执行可避免跨线程 repaint 与异步状态同步
    pub fn execute(&self, task: Task) -> TaskResult {
        TaskResult {
            id: 0,
            result: handle(&self.pool, task).map_err(|e| e.to_string()),
        }
    }
}

fn handle(pool: &SqlitePool, task: Task) -> Result<ResultData> {
    let data = match task {
        Task::Login { username, password } => {
            ResultData::LoggedIn(service::login(pool, &username, &password)?)
        }
        Task::LoadModels => ResultData::Models(service::list_models(pool)?),
        Task::EnsureModel { name } => {
            service::ensure_model(pool, &name)?;
            ResultData::Models(service::list_models(pool)?)
        }
        Task::ListSuppliers => ResultData::Suppliers(service::list_suppliers(pool)?),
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
        Task::SetQuote {
            auth,
            id,
            items,
            line_discounts,
            order_discount,
        } => {
            service::set_quote_discounted(
                pool,
                &auth,
                &id,
                &items,
                &line_discounts,
                order_discount,
            )?;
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
        Task::ReplaceConsume {
            auth,
            id,
            usage_id,
            item,
        } => {
            service::replace_consumed_part(pool, &auth, &id, &usage_id, &item)?;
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
        Task::PickupRepair { auth, id } => {
            service::pickup_repair(pool, &auth, &id)?;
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
        Task::AddDepositMixed { auth, id, payments } => {
            service::add_deposit_mixed(pool, &auth, &id, &payments)?;
            ResultData::Unit
        }
        Task::PayMixed { auth, id, payments } => {
            service::pay_repair_mixed(pool, &auth, &id, &payments)?;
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
        Task::AddRepairAttachment {
            auth,
            id,
            stage,
            file_name,
            bytes,
            note,
        } => {
            service::add_repair_attachment(pool, &auth, &id, stage, &file_name, &bytes, &note)?;
            ResultData::Unit
        }
        Task::DeleteRepairAttachment {
            auth,
            id,
            attachment_id,
        } => {
            service::delete_repair_attachment(pool, &auth, &id, &attachment_id)?;
            ResultData::Unit
        }
        Task::PreviewRepairAttachment {
            auth,
            id,
            attachment_id,
        } => {
            let preview = service::repair_attachment_preview(pool, &auth, &id, &attachment_id)?;
            ResultData::AttachmentPreview(preview)
        }
        Task::AddManualRepairLog { auth, id, content } => {
            service::add_manual_repair_log(pool, &auth, &id, &content)?;
            ResultData::Unit
        }
        Task::VoidRepairEvent {
            auth,
            id,
            event_id,
        } => {
            service::void_repair_event(pool, &auth, &id, &event_id)?;
            ResultData::Unit
        }
        Task::SaveRepairInspection {
            auth,
            id,
            items,
            remark,
        } => {
            service::save_repair_inspection(pool, &auth, &id, &items, &remark)?;
            ResultData::Unit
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
            discount,
            customer_id,
        } => {
            service::create_sale(
                pool,
                &auth,
                &items,
                method,
                paid,
                discount,
                customer_id.as_deref(),
            )?;
            ResultData::Unit
        }
        Task::CreateSaleMixed { auth, items, payments, discount, customer_id } => {
            service::create_sale_mixed(pool, &auth, &items, &payments, discount, customer_id.as_deref())?;
            ResultData::Unit
        }
        Task::RepayCreditMixed { auth, id, payments } => {
            service::repay_credit_mixed(pool, &auth, &id, &payments)?;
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
        Task::ReturnSaleAuto { auth, id, lines } => {
            service::return_sale_auto(pool, &auth, &id, &lines)?;
            ResultData::Unit
        }
        Task::ShiftCurrent => ResultData::Shift(service::current_shift(pool)?),
        Task::OpenShift { auth, opening_cash } => {
            service::open_shift(pool, &auth, opening_cash)?;
            ResultData::Shift(service::current_shift(pool)?)
        }
        Task::CloseShift { auth, counted_cash, note } => {
            ResultData::ShiftClosed(service::close_shift(pool, &auth, counted_cash, &note)?)
        }
        Task::ShiftList => ResultData::Shifts(service::list_shifts(pool)?),
          Task::PayPurchase { auth, order_id, amount, method, note } => {
              service::pay_purchase(pool, &auth, &order_id, amount, method, &note)?;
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
        Task::CreateCustomer { auth, draft } => {
            service::save_customer(pool, &auth, &draft)?;
            ResultData::Unit
        }
        Task::UpdateCustomer { auth, id, draft } => {
            service::update_customer(pool, &auth, &id, &draft)?;
            ResultData::Unit
        }
        Task::DeleteCustomer { auth, id } => {
            service::delete_customer(pool, &auth, &id)?;
            ResultData::Unit
        }
        Task::SaveSupplier {
            auth,
            draft,
            supplier_id,
        } => {
            service::save_supplier(pool, &auth, &draft, supplier_id.as_deref())?;
            ResultData::Unit
        }
        Task::DeleteSupplier { auth, id } => {
            service::delete_supplier(pool, &auth, &id)?;
            ResultData::Unit
        }
        Task::Dashboard { auth } => ResultData::Dashboard(service::dashboard(pool, &auth)?),
        Task::Reports { auth } => ResultData::Reports(service::reports(pool, &auth)?),
    Task::Backup { auth } => {
        auth.require(Permission::Backup)?;
        ResultData::Text(service::backup_now(pool)?)
    }
    Task::PrintDocument { auth, document } => {
        let settings = service::load_settings(pool)?;
        let ready = crate::print::prepare_print(pool, &auth, &settings, &document)?;
        ResultData::PrintPreview(ready)
    }
    Task::LoadDemoData { auth } => {
        service::load_demo_data(pool, &auth)?;
        ResultData::DataReset("测试数据已载入".into())
    }
    Task::ClearBusinessData { auth, scope } => {
        let backup = service::clear_business_data(pool, &auth, &scope)?;
        ResultData::DataReset(format!("所选数据已清空，已自动备份：{backup}"))
    }
        Task::MigrateDataDir { auth, dir } => {
            ResultData::Text(service::migrate_data_dir(pool, &auth, &dir)?)
        }
        Task::ChangePassword {
            auth,
            old_password,
            new_password,
        } => {
            service::change_password(pool, &auth, &old_password, &new_password)?;
            ResultData::Text("密码已修改".into())
        }
        Task::ListUsers { auth } => ResultData::Users(service::list_users(pool, &auth)?),
        Task::SaveUser {
            auth,
            user_id,
            draft,
        } => {
            service::save_user(pool, &auth, user_id.as_deref(), &draft)?;
            ResultData::Unit
        }
        Task::LoadSettings => ResultData::Settings(service::load_settings(pool)?),
        Task::SaveSettings { auth, settings } => {
            service::save_settings(pool, &auth, &settings)?;
            ResultData::Unit
        }
        Task::ListMoves {
            auth,
            part_id,
            keyword,
        } => ResultData::Moves(service::list_stock_moves(
            pool,
            &auth,
            part_id.as_deref(),
            &keyword,
        )?),
        Task::AdjustStock {
            auth,
            part_id,
            delta,
            reason,
        } => {
            service::adjust_stock(pool, &auth, &part_id, delta, &reason)?;
            ResultData::Unit
        }
        Task::ScrapStock {
            auth,
            part_id,
            qty,
            reason,
        } => {
            service::scrap_stock(pool, &auth, &part_id, qty, &reason)?;
            ResultData::Unit
        }
        Task::ReverseMove {
            auth,
            move_id,
            reason,
        } => {
            service::reverse_stock_move(pool, &auth, &move_id, &reason)?;
            ResultData::Unit
        }
        Task::CreateStocktake { auth } => {
            let id = service::create_stocktake(pool, &auth)?;
            let items = service::stocktake_detail(pool, &auth, &id)?;
            ResultData::StocktakeItems(id, items)
        }
        Task::ConfirmStocktake {
            auth,
            stocktake_id,
            actuals,
        } => {
            service::confirm_stocktake(pool, &auth, &stocktake_id, &actuals)?;
            ResultData::Unit
        }
        Task::CancelStocktake { auth, stocktake_id } => {
            service::cancel_stocktake(pool, &auth, &stocktake_id)?;
            ResultData::Unit
        }
        Task::ListStocktakes { auth } => {
            ResultData::Stocktakes(service::list_stocktakes(pool, &auth)?)
        }
        Task::StocktakeDetail { auth, stocktake_id } => {
            let items = service::stocktake_detail(pool, &auth, &stocktake_id)?;
            ResultData::StocktakeItems(stocktake_id, items)
        }
        Task::UpdateFault {
            auth,
            id,
            fault_desc,
        } => {
            service::update_fault(pool, &auth, &id, &fault_desc)?;
            ResultData::Unit
        }
        Task::MarkUnrepairable { auth, id, reason } => {
            service::mark_unrepairable(pool, &auth, &id, &reason)?;
            ResultData::Unit
        }
        Task::MarkOutsourced { auth, id, note } => {
            service::mark_outsourced(pool, &auth, &id, &note)?;
            ResultData::Unit
        }
        Task::ResumeRepair { auth, id } => {
            service::resume_repair(pool, &auth, &id)?;
            ResultData::Unit
        }
        Task::ReopenRepair { auth, id } => {
            service::reopen_repair(pool, &auth, &id)?;
            ResultData::Unit
        }
        Task::PurchaseDetail { auth, id } => {
            ResultData::PurchaseDetail(service::purchase_detail(pool, &auth, &id)?)
        }
        Task::CancelPurchase { auth, id } => {
            service::cancel_purchase(pool, &auth, &id)?;
            ResultData::Unit
        }
        Task::SaleDetail { auth, id } => {
            ResultData::SaleDetail(service::sale_detail(pool, &auth, &id)?)
        }
        Task::ExportReport { auth } => {
            ResultData::Text(service::export_report_csv(pool, &auth)?)
        }
        Task::ListDictionaries => ResultData::Dictionaries(service::list_dictionaries(pool)?),
        Task::AddDictionaryItem {
            auth,
            section,
            name,
            value,
            category_id,
        } => {
            service::add_dictionary_item(pool, &auth, section, &name, &value, &category_id)?;
            ResultData::Unit
        }
        Task::UpdateDictionaryItem {
            auth,
            section,
            id,
            name,
            value,
            category_id,
        } => {
            service::update_dictionary_item(pool, &auth, section, &id, &name, &value, &category_id)?;
            ResultData::Unit
        }
        Task::DeleteDictionaryItem { auth, section, id } => {
            service::delete_dictionary_item(pool, &auth, section, &id)?;
            ResultData::Unit
        }
        Task::ListIncomeExpenses { auth } => {
            ResultData::Expenses(service::list_income_expenses(pool, &auth)?)
        }
        Task::CreateIncomeExpense {
            auth,
            kind,
            item_id,
            amount,
            method_id,
            store_id,
            remarks,
        } => {
            service::create_income_expense(
                pool, &auth, &kind, &item_id, amount, &method_id, &store_id, &remarks,
            )?;
            ResultData::Unit
        }
        Task::ListRecycleOrders { auth } => {
            ResultData::Recycles(service::list_recycle_orders(pool, &auth)?)
        }
        Task::CreateRecycleOrder {
            auth,
            customer_name,
            phone,
            serial_number,
            part_id,
            qty,
            price,
            method_id,
            store_id,
            remarks,
        } => {
            service::create_recycle_order(
                pool,
                &auth,
                &customer_name,
                &phone,
                &serial_number,
                &part_id,
                qty,
                price,
                &method_id,
                &store_id,
                &remarks,
            )?;
            ResultData::Unit
        }
        Task::VoidRecycleOrder {
            auth,
            recycle_id,
            reason,
        } => {
            service::void_recycle_order(pool, &auth, &recycle_id, &reason)?;
            ResultData::Unit
        }
    };
    Ok(data)
}
