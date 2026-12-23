use super::*;

#[test]
fn folders_come_first_by_name_and_a_shut_one_hides_what_is_in_it() {
    let (a, b, c) = (SymbolId::new(), SymbolId::new(), SymbolId::new());
    let entries = vec![
        (a, "Hero/Parts/HEAD".to_owned(), SymbolKind::Graphic),
        (b, "Ball".to_owned(), SymbolKind::Graphic),
        (c, "Hero/Body".to_owned(), SymbolKind::MovieClip),
    ];
    let names: Vec<&str> = entries.iter().map(|(_, n, _)| n.as_str()).collect();
    let mut all = folders::folders_of(names);
    all.push("Aside".to_owned());
    let shut = rows(&entries, &all, &HashSet::new());
    let lines: Vec<String> = shut.iter().map(line).collect();
    assert_eq!(lines, ["+Aside", "+Hero", "Ball"]);
    let open: HashSet<String> = ["Hero".to_owned(), "Hero/Parts".to_owned()].into();
    let lines: Vec<String> = rows(&entries, &all, &open).iter().map(line).collect();
    assert_eq!(
        lines,
        [
            "+Aside",
            "-Hero",
            " -Hero/Parts",
            "  Hero/Parts/HEAD",
            " Hero/Body",
            "Ball"
        ]
    );
}

fn line(row: &Row) -> String {
    match row {
        Row::Folder { path, depth, open } => {
            format!(
                "{}{}{path}",
                " ".repeat(*depth),
                if *open { '-' } else { '+' }
            )
        }
        Row::Symbol { name, depth, .. } => format!("{}{name}", " ".repeat(*depth)),
    }
}
