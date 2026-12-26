use std::collections::BTreeSet;

use crate::analysis::analyse;
use crate::syntax::concrete::{Node, parse};

const KEYWORD: &str = "match";
const API: &str = "astral.";
const SHOWN: usize = 3;

pub struct Finding {
    pub start: usize,
    pub message: String,
}

fn matches_in<'t>(node: Node<'t>, found: &mut Vec<Node<'t>>) {
    if matches!(node.kind(), "match_statement" | "match_expression") {
        found.push(node);
    }

    for child in node.children() {
        matches_in(child, found);
    }
}

fn message(owner: &str, missing: &[&str], gives_a_value: bool) -> String {
    let opening = if gives_a_value { "->" } else { "then" };
    let shown: Vec<String> = missing
        .iter()
        .take(SHOWN)
        .map(|member| format!("{owner}.{member}"))
        .collect();

    let more = match missing.len().saturating_sub(SHOWN) {
        0 => String::new(),
        more => format!(" and {more} more"),
    };

    format!(
        "This match has no case for {}{more}; add one, or end with case _ {opening}",
        shown.join(", ")
    )
}

/// Every `match` over the members of one enum that leaves some of them out and has no `case _`.
/// `members` lists the members of an enum by its path, and nothing for any other path.
pub fn findings(source: &str, members: &dyn Fn(&str) -> Vec<String>) -> Vec<Finding> {
    if !source.contains(KEYWORD) {
        return Vec::new();
    }

    let tree = parse(source);
    let mut found = Vec::new();
    matches_in(tree.root_node(), &mut found);

    if found.is_empty() {
        return Vec::new();
    }

    let analysis = analyse(source);
    let text = |node: Node| &source[node.start_byte()..node.end_byte()];

    let member_of = |pattern: Node| -> Option<(Option<String>, String)> {
        if pattern.kind() == "choice_expression" {
            let member = pattern.child_by_field_name("field")?;
            return Some((None, text(member).to_owned()));
        }

        let table = Some(pattern)
            .filter(|pattern| pattern.kind() == "dot_index_expression")?
            .child_by_field_name("table")?;
        let member = pattern.child_by_field_name("field")?;
        let alias = analysis
            .references
            .iter()
            .find(|reference| reference.span.start == table.start_byte())
            .filter(|_| table.kind() == "identifier")
            .and_then(|reference| analysis.alias_of(reference.symbol));
        let owner = alias.unwrap_or_else(|| text(table));

        owner
            .starts_with(API)
            .then(|| (Some(owner.to_owned()), text(member).to_owned()))
    };

    let missing_in = |node: Node| -> Option<Finding> {
        let mut owners = BTreeSet::new();
        let mut covered = BTreeSet::new();

        for arm in node.children_by_field_name("arm") {
            for pattern in arm.children_by_field_name("pattern") {
                let (owner, member) = member_of(pattern)?;
                owners.extend(owner);

                if arm.child_by_field_name("condition").is_none() {
                    covered.insert(member);
                }
            }
        }

        let owner = owners.pop_first().filter(|_| owners.is_empty())?;
        let known = members(&owner);
        let missing: Vec<&str> = known
            .iter()
            .map(String::as_str)
            .filter(|member| !covered.contains(*member))
            .collect();

        (!missing.is_empty()).then(|| Finding {
            start: node.start_byte(),
            message: message(&owner, &missing, node.kind() == "match_expression"),
        })
    };

    found.into_iter().filter_map(missing_in).collect()
}

#[cfg(test)]
mod tests {
    use super::findings;

    fn messages(source: &str) -> Vec<String> {
        let members = |path: &str| match path {
            "astral.Size" => ["Small", "Medium", "Large", "Huge", "Giant"]
                .map(str::to_owned)
                .to_vec(),
            _ => Vec::new(),
        };

        findings(source, &members)
            .into_iter()
            .map(|finding| finding.message)
            .collect()
    }

    #[test]
    fn a_match_that_leaves_out_members_is_found() {
        let source = "match size do\ncase astral.Size.Small, astral.Size.Medium then f()\ncase astral.Size.Large if on then g()\nend";

        assert_eq!(
            messages(source),
            [
                "This match has no case for astral.Size.Large, astral.Size.Huge, astral.Size.Giant; add one, or end with case _ then"
            ]
        );
    }

    #[test]
    fn a_case_can_leave_out_the_enum_that_another_one_names() {
        let source = "match size do\ncase astral.Size.Small, .Medium then f()\ncase .Large, .Huge then g()\nend";

        assert_eq!(
            messages(source),
            ["This match has no case for astral.Size.Giant; add one, or end with case _ then"]
        );
    }

    #[test]
    fn a_match_that_gives_a_value_is_checked_too() {
        assert_eq!(
            messages(
                "local a = match size do case astral.Size.Small, astral.Size.Medium, astral.Size.Large, astral.Size.Huge -> 1 end"
            ),
            ["This match has no case for astral.Size.Giant; add one, or end with case _ ->"]
        );
    }

    #[test]
    fn many_members_are_counted_and_local_names_are_followed() {
        let source = "local Size = astral.Size\nlocal fn f(size)\n\tmatch size do\n\tcase Size.Small then f()\n\tend\nend";

        assert_eq!(
            messages(source),
            [
                "This match has no case for astral.Size.Medium, astral.Size.Large, astral.Size.Huge and 1 more; add one, or end with case _ then"
            ]
        );
    }

    #[test]
    fn a_match_that_covers_everything_or_mixes_patterns_is_fine() {
        for arms in [
            "case astral.Size.Small then f() case _ then g()",
            "case astral.Size.Small, 5 then f()",
            "case astral.Size.Small, astral.Size.Medium, astral.Size.Large, astral.Size.Huge, astral.Size.Giant then f()",
            "case { size = astral.Size.Small } then f()",
            "case other.Size.Small then f()",
            "case astral.Unknown.Small then f()",
            "",
        ] {
            assert!(
                messages(&format!("match size do {arms} end")).is_empty(),
                "{arms}"
            );
        }
    }
}
