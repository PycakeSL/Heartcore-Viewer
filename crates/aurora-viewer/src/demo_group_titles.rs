//! AURORA_DEMO_GROUP_TITLES: the Group titles window, open at frame 600.
//! The demo server answers the titles of every group, keeps the title chosen
//! in each (GroupTitleUpdate) and names the active group with it
//! (ActivateGroup → AgentDataUpdate), as the grid does. "Aurora Builders"
//! also offers a role whose title is blank: the window lists it as
//! "<Blank title>" and it is not worn at the start.

use aurora_net::groups::GroupTitle;
use aurora_net::{NetCommand, NetEvent};
use std::collections::HashMap;
use std::sync::Mutex;
use uuid::Uuid;

use super::{DEMO_GROUP1, DEMO_GROUP2, DEMO_GROUP3};

/// The roles of the two other groups (their "everyone" role is nil).
const WOLF_OFFICERS: Uuid = Uuid::from_u128(0x6E41_0000_0000_0000_0000_0000_0000_0002);
const WOLF_OWNERS: Uuid = Uuid::from_u128(0x6E41_0000_0000_0000_0000_0000_0000_0001);
const MARKET_OFFICERS: Uuid = Uuid::from_u128(0x6E42_0000_0000_0000_0000_0000_0000_0002);
/// The role of "Aurora Builders" the demo wears (demo_group.rs).
const BUILDERS: Uuid = Uuid::from_u128(0x6E40_0000_0000_0000_0000_0000_0000_0003);
/// A role of "Aurora Builders" whose title is blank. Listed, not worn.
const BUILDERS_BLANK: Uuid = Uuid::from_u128(0x6E40_0000_0000_0000_0000_0000_0000_0004);

/// The title chosen in each group (GroupTitleUpdate), the demo's own.
static SELECTED: Mutex<Option<HashMap<Uuid, Uuid>>> = Mutex::new(None);

pub fn on() -> bool {
    std::env::var_os("AURORA_DEMO_GROUP_TITLES").is_some()
}

fn titles(group: &Uuid) -> Option<Vec<(String, Uuid)>> {
    let member = aurora_i18n::tr!("demo-group-member").to_owned();
    Some(match *group {
        DEMO_GROUP1 => vec![
            (member, Uuid::nil()),
            (aurora_i18n::tr!("demo-builder").to_owned(), BUILDERS),
            (String::new(), BUILDERS_BLANK),
        ],
        DEMO_GROUP2 => vec![
            (member, Uuid::nil()),
            (aurora_i18n::tr!("demo-group-officer").to_owned(), WOLF_OFFICERS),
            (aurora_i18n::tr!("demo-group-founder").to_owned(), WOLF_OWNERS),
        ],
        DEMO_GROUP3 => vec![
            (member, Uuid::nil()),
            (aurora_i18n::tr!("demo-group-officer").to_owned(), MARKET_OFFICERS),
        ],
        _ => return None,
    })
}

fn group_name(group: &Uuid) -> String {
    match *group {
        DEMO_GROUP1 => "Aurora Builders".into(),
        DEMO_GROUP2 => aurora_i18n::tr!("demo-northern-wolves").into(),
        DEMO_GROUP3 => aurora_i18n::tr!("common-plaza-market").into(),
        _ => String::new(),
    }
}

/// The title worn in `group`: the one chosen, else Builder in "Aurora
/// Builders" and the members' title elsewhere.
fn selected(group: &Uuid) -> Uuid {
    let chosen = SELECTED.lock().ok().and_then(|s| s.as_ref().and_then(|m| m.get(group).copied()));
    chosen.unwrap_or(if *group == DEMO_GROUP1 { BUILDERS } else { Uuid::nil() })
}

/// The demo server's answers in this scenario.
pub fn reply(cmd: &NetCommand) -> Option<Vec<NetEvent>> {
    if !on() {
        return None;
    }
    match cmd {
        NetCommand::GroupTitlesRequest { group, request } => {
            let chosen = selected(group);
            let list = titles(group)?
                .into_iter()
                .map(|(title, role)| GroupTitle {
                    title,
                    role,
                    selected: role == chosen,
                })
                .collect();
            Some(vec![NetEvent::GroupTitles {
                group: *group,
                request: *request,
                titles: list,
            }])
        }
        NetCommand::GroupTitleUpdate { group, role } => {
            log::info!("demo group titles: GroupTitleUpdate {group} {role}");
            if let Ok(mut s) = SELECTED.lock() {
                s.get_or_insert_with(HashMap::new).insert(*group, *role);
            }
            Some(Vec::new())
        }
        NetCommand::ActivateGroup(group) => {
            log::info!("demo group titles: ActivateGroup {group}");
            let role = selected(group);
            let title = titles(group)
                .and_then(|l| l.into_iter().find(|(_, r)| *r == role).map(|(t, _)| t))
                .unwrap_or_default();
            Some(vec![NetEvent::ActiveGroup {
                id: *group,
                name: group_name(group),
                title,
            }])
        }
        _ => None,
    }
}
