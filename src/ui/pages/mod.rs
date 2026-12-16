
use crate::ui::*;
use crate::ui::App;

mod dashboard;
mod repairs;
mod inventory;
mod purchase;
mod sale;
mod customers;
mod suppliers;
mod finance;
mod recycle;
mod dictionaries;
mod reports;
mod settings;

impl App {
    pub(crate) fn page_view(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> AnyElement {
        match self.page {
            Page::Dashboard => self.dashboard_view(window, cx).into_any_element(),
            Page::Repairs => self.repairs_view(window, cx).into_any_element(),
            Page::Inventory => self.inventory_view(window, cx).into_any_element(),
            Page::Purchase => self.purchase_view(window, cx).into_any_element(),
            Page::Sale => self.sale_view(window, cx).into_any_element(),
            Page::Customers => self.customers_view(window, cx).into_any_element(),
            Page::Suppliers => self.suppliers_view(window, cx).into_any_element(),
            Page::Finance => self.finance_view(window, cx).into_any_element(),
            Page::Recycle => self.recycle_view(window, cx).into_any_element(),
            Page::Reports => self.reports_view(window, cx).into_any_element(),
            Page::Dictionary => self.dictionary_view(window, cx).into_any_element(),
            Page::Settings => self.settings_view(window, cx).into_any_element(),
        }
    }
}
