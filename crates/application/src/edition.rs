//! The preview and every publisher use the same ordered, filtered outline.
//! A folder's switch applies to its own heading and body, not its descendants.
use crate::Output;
use lunita_domain::{Id, Node, Project};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edition {
    pub format: Output,
    pub author: String,
    pub scene_titles: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Section<'a> {
    pub node: &'a Node,
    pub heading: Option<&'a str>,
    pub depth: usize,
    pub separator: bool,
}

impl Edition {
    pub fn new(format: Output) -> Self {
        Self {
            format,
            author: String::new(),
            scene_titles: true,
        }
    }

    pub fn sections<'a>(&self, project: &'a Project) -> Vec<Section<'a>> {
        let mut result = Vec::new();
        let mut pending = vec![(Id::MANUSCRIPT, 1)];
        let mut previous_prose = false;
        while let Some((id, depth)) = pending.pop() {
            let node = project.node(id).expect("tree checked on open");
            let root = id == Id::MANUSCRIPT;
            let eligible = node.details.compile && (!root || node.characters > 0);
            let show = !root && (self.scene_titles || node.is_folder());
            let level = depth + usize::from(eligible && show);
            pending.extend(node.children.iter().rev().map(|&child| (child, level)));
            if !eligible || (!show && node.characters == 0) {
                continue;
            }
            result.push(Section {
                node,
                heading: show.then_some(node.title.as_str()),
                depth,
                separator: !show && previous_prose,
            });
            previous_prose = node.characters > 0;
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lunita_domain::Kind;

    #[test]
    fn private_headings_never_reappear_in_a_publication() {
        let mut p = Project::new("Una historia").unwrap();
        let part = p.add(Id::MANUSCRIPT, Kind::Folder, "Secreto").unwrap();
        p.details_mut(part).unwrap().compile = false;
        let a = p.add(part, Kind::Text, "Borrador").unwrap();
        let b = p.add(part, Kind::Text, "Final provisional").unwrap();
        for id in [a, b] {
            p.update_counts(id, 4, 23).unwrap();
        }
        p.add(Id::RESEARCH, Kind::Text, "Notas").unwrap();
        let mut edition = Edition::new(Output::Epub);
        let visible = edition.sections(&p);
        assert_eq!(visible.len(), 2);
        assert_eq!(visible[0].depth, 1);
        assert_eq!(visible[1].heading, Some("Final provisional"));
        edition.scene_titles = false;
        let hidden = edition.sections(&p);
        assert_eq!(hidden.iter().map(|s| s.node.id).collect::<Vec<_>>(), [a, b]);
        assert!(hidden.iter().all(|s| s.heading.is_none()));
        assert!(!hidden[0].separator);
        assert!(hidden[1].separator);
    }
}
