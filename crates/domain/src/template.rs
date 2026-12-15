//! Starting structures only. Once created, every node is a normal editable item.
use crate::{Id, Kind, Project, TreeError};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Template {
    #[default]
    Blank,
    Novel,
    Story,
}

impl Template {
    pub fn start(self, title: &str) -> Result<(Project, Id), TreeError> {
        let mut p = Project::new(title)?;
        let first = match self {
            Self::Blank => p.add(Id::MANUSCRIPT, Kind::Text, "Capítulo 1")?,
            Self::Novel => {
                let part = p.add(Id::MANUSCRIPT, Kind::Folder, "Parte I")?;
                let chapter = p.add(part, Kind::Text, "Capítulo 1")?;
                for group in ["Personajes", "Lugares"] {
                    p.add(Id::RESEARCH, Kind::Folder, group)?;
                }
                chapter
            }
            Self::Story => {
                let first = p.add(Id::MANUSCRIPT, Kind::Text, "Inicio")?;
                p.add(Id::MANUSCRIPT, Kind::Text, "Nudo")?;
                p.add(Id::MANUSCRIPT, Kind::Text, "Desenlace")?;
                first
            }
        };
        Ok((p, first))
    }
}
