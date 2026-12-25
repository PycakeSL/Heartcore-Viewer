// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   llcommon/tea.cpp, llcommon/tea.h
//     Copyright (C) 2012 arminweatherwax
//     Boost Software License 1.0
//   newview/fsgridhandler.cpp
//     Copyright (C) 2010, Linden Research, Inc.
//     Copyright (C) 2012, arminweatherwax
//     Authors: James Cook, Richard Nelson
//     originally LGPL 2.1 only
//   newview/fsgridhandler.h
//     Copyright (C) 2010, Linden Research, Inc.
//     Copyright (C) 2012, arminweatherwax
//     Authors: James Cook
//     originally LGPL 2.1 only
//   newview/lfsimfeaturehandler.cpp, newview/lfsimfeaturehandler.h
//     Copyright (C) 2013 Liru Færs
//     originally LGPL 2.1 or later
//     with changes by Christopher Colosi (COLOSI, OpenSim multi-currency
//     support)
//   newview/llfloaterbuycurrency.cpp, newview/llfloaterbuycurrency.h,
//   newview/llstartup.cpp, newview/llstartup.h, newview/llstatusbar.cpp,
//   newview/llstatusbar.h, newview/llviewernetwork.cpp,
//   newview/llviewernetwork.h
//     Copyright (C) 2010, Linden Research, Inc.
//     originally LGPL 2.1 only
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! Application bridge for the Buy L$ window: which helper page the grid
//! has, the outcome of a purchase, and the offline currency helper of the
//! demo.

use super::*;
use aurora_net::currency::{CurrencyError, CurrencyQuote};

/// Stand-in for the helper page in demo mode: its requests are answered by
/// `demo_currency_command` and never leave the viewer.
const DEMO_HELPER: &str = "demo://currency/";

impl App {
    /// The grid's helper pages (currency.php, landtool.php), or the demo's
    /// (LLGridManager::getHelperURI).
    pub(super) fn currency_helper(&self) -> Option<String> {
        if self.demo {
            return Some(DEMO_HELPER.into());
        }
        aurora_net::currency::helper_uri(&self.settings.login_uri()).map(str::to_owned)
    }

    /// LLStatusBar::onClickBuyCurrency.
    pub(super) fn open_buy_currency(&mut self) {
        if let Some(helper) = self.currency_helper() {
            self.buy_currency_ui.open(&mut self.world, helper);
        }
    }

    /// LLFloaterBuyCurrencyUI::draw: BuyLindenDollarSuccess once bought.
    pub(super) fn currency_bought(&mut self, result: Result<(), CurrencyError>) {
        if self.buy_currency_ui.bought(result) {
            self.world.notifications.push(
                crate::world::notifications::Kind::Info,
                aurora_i18n::tr!("currency-title"),
                aurora_i18n::tr!("currency-bought"),
                crate::world::notifications::Data::Url(ui::buy_currency::ACCOUNT_URL.into()),
            );
        }
    }

    /// AURORA_DEMO_BUY_CURRENCY: a balance, and the window in the state its
    /// mode names (docs/TESTING.md).
    pub(super) fn demo_buy_currency(&mut self) {
        let Ok(mode) = std::env::var("AURORA_DEMO_BUY_CURRENCY") else {
            return;
        };
        self.world.apply(NetEvent::Balance(479));
        if mode != "click"
            && let Some(helper) = self.currency_helper()
        {
            self.buy_currency_ui.demo(&mut self.world, helper, &mode);
        }
    }

    /// The demo's currency helper: an invented rate, and a purchase that
    /// only moves the simulated balance. No real L$, no request sent.
    pub(super) fn demo_currency_command(&mut self, cmd: &NetCommand) -> bool {
        match cmd {
            NetCommand::CurrencyQuote { amount, .. } => {
                let mode = std::env::var("AURORA_DEMO_BUY_CURRENCY").unwrap_or_default();
                let result = if mode == "error" {
                    Err(CurrencyError {
                        message: aurora_i18n::tr!("demo-currency-refused").into(),
                        uri: "https://secondlife.com/my/lindex/".into(),
                    })
                } else {
                    let cents = (i64::from(*amount) * 32 / 100 + 149).min(i64::from(i32::MAX)) as i32;
                    Ok(CurrencyQuote {
                        amount: *amount,
                        usd_cents: Some(cents),
                        local_cost: Some(format!("US$ {}.{:02}", cents / 100, cents % 100)),
                        confirm: match mode.as_str() {
                            "password" => "password",
                            "direct" => "",
                            _ => "click",
                        }
                        .into(),
                    })
                };
                self.on_app_event(NetEvent::CurrencyQuote { amount: *amount, result });
                true
            }
            NetCommand::BuyCurrency { quote, .. } => {
                log::info!("demo action: achat de L$ {} (simulé)", quote.amount);
                let balance = self.world.balance.unwrap_or(0).saturating_add(quote.amount);
                self.on_app_event(NetEvent::CurrencyBought(Ok(())));
                self.world.apply(NetEvent::Balance(balance));
                true
            }
            _ => false,
        }
    }
}
