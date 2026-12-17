//! A profile is an existing research document. Its title, label, synopsis,
//! notes, rich text and snapshots always have a single authoritative source.
use crate::{Id, Project, TreeError};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Category {
    #[default]
    Character,
    Place,
    Plot,
}

impl Category {
    pub const ALL: [Self; 3] = [Self::Character, Self::Place, Self::Plot];
    pub fn label(self) -> &'static str {
        match self {
            Self::Character => "Personajes",
            Self::Place => "Lugares",
            Self::Plot => "Tramas",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    category: Category,
    scenes: Arc<BTreeSet<Id>>,
}
impl Profile {
    pub fn category(&self) -> Category {
        self.category
    }
    /// Includes references temporarily outside the manuscript, e.g. in Trash.
    pub fn scenes(&self) -> &BTreeSet<Id> {
        &self.scenes
    }
}

#[derive(Default, Clone, Debug)]
pub(crate) struct Atlas {
    profiles: BTreeMap<Id, Profile>,
    // The Inspector can query a single scene without scanning the whole book.
    by_scene: BTreeMap<Id, BTreeSet<Id>>,
}

impl Atlas {
    pub(super) fn contains(&self, id: Id) -> bool {
        self.profiles.contains_key(&id)
    }
    fn unlink(&mut self, profile: Id, scene: Id) {
        if let Some(entries) = self.by_scene.get_mut(&scene) {
            entries.remove(&profile);
            if entries.is_empty() {
                self.by_scene.remove(&scene);
            }
        }
    }
    fn remove(&mut self, id: Id) -> bool {
        let Some(profile) = self.profiles.remove(&id) else {
            return false;
        };
        for &scene in profile.scenes() {
            self.unlink(id, scene);
        }
        true
    }
    pub(super) fn purge(&mut self, removed: &[Id]) {
        for &id in removed {
            self.remove(id);
            if let Some(entries) = self.by_scene.remove(&id) {
                for owner in entries {
                    if let Some(profile) = self.profiles.get_mut(&owner) {
                        Arc::make_mut(&mut profile.scenes).remove(&id);
                    }
                }
            }
        }
    }
}

impl Project {
    pub fn profile(&self, id: Id) -> Option<&Profile> {
        self.atlas.profiles.get(&id)
    }
    pub fn profiles(&self) -> impl Iterator<Item = (Id, &Profile)> {
        self.atlas.profiles.iter().map(|(&id, p)| (id, p))
    }
    pub fn visible_profiles(&self) -> impl Iterator<Item = (Id, &Profile)> {
        self.profiles()
            .filter(|(id, _)| self.root(*id) == Some(Id::RESEARCH))
    }
    /// Count each edge once, even when a profile and one of its scenes
    /// both belong to the subtree being permanently removed.
    pub fn affected_links(&self, removed: &BTreeSet<Id>) -> usize {
        let mut total = 0;
        for id in removed {
            if let Some(profiles) = self.atlas.by_scene.get(id) {
                total += profiles.len();
            }
            if let Some(profile) = self.profile(*id) {
                total += profile.scenes().difference(removed).count();
            }
        }
        total
    }
    pub fn profiles_for(&self, scene: Id) -> impl Iterator<Item = Id> + '_ {
        self.atlas
            .by_scene
            .get(&scene)
            .into_iter()
            .flatten()
            .copied()
            .filter(move |&id| {
                self.root(scene) == Some(Id::MANUSCRIPT) && self.root(id) == Some(Id::RESEARCH)
            })
    }
    /// Profiles sharing scenes, ranked by actual overlaps in the manuscript.
    /// Only the profile's scene links are visited, never a manuscript body.
    pub fn overlaps(&self, id: Id) -> Vec<(Id, usize)> {
        let mut shared = BTreeMap::<Id, usize>::new();
        if let Some(profile) = self.profile(id)
            && self.is_reference(id)
        {
            for &scene in profile.scenes() {
                for other in self.profiles_for(scene).filter(|&other| other != id) {
                    *shared.entry(other).or_default() += 1;
                }
            }
        }
        let mut ranked = shared.into_iter().collect::<Vec<_>>();
        ranked.sort_unstable_by_key(|&(other, count)| (std::cmp::Reverse(count), other));
        ranked
    }
    pub fn is_scene(&self, id: Id) -> bool {
        self.root(id) == Some(Id::MANUSCRIPT) && self.node(id).is_some_and(|n| !n.is_folder())
    }
    pub fn is_reference(&self, id: Id) -> bool {
        self.root(id) == Some(Id::RESEARCH) && self.node(id).is_some_and(|n| !n.is_folder())
    }
    pub fn set_category(&mut self, id: Id, category: Option<Category>) -> Result<bool, TreeError> {
        if !self.is_reference(id) {
            return Err(TreeError::Reference);
        }
        match category {
            Some(kind) if self.profile(id).is_some_and(|p| p.category == kind) => Ok(false),
            Some(kind) => {
                self.index_profile(id, kind)?;
                Ok(true)
            }
            None => Ok(self.atlas.remove(id)),
        }
    }
    /// Rebuild a persisted profile even if its source was moved to Trash.
    pub fn index_profile(&mut self, id: Id, category: Category) -> Result<(), TreeError> {
        if self.node(id).is_none_or(|n| n.is_folder()) {
            return Err(TreeError::Invalid);
        }
        self.atlas
            .profiles
            .entry(id)
            .and_modify(|p| p.category = category)
            .or_insert(Profile {
                category,
                scenes: Arc::default(),
            });
        Ok(())
    }
    /// Rebuild by stable identifiers. Trashed scenes and scenes temporarily in
    /// Research become visible again when returned to the manuscript.
    pub fn index_link(&mut self, profile: Id, scene: Id) -> Result<bool, TreeError> {
        if profile == scene || self.node(scene).is_none_or(|n| n.is_folder()) {
            return Err(TreeError::Invalid);
        }
        let record = self
            .atlas
            .profiles
            .get_mut(&profile)
            .ok_or(TreeError::Missing)?;
        if !Arc::make_mut(&mut record.scenes).insert(scene) {
            return Ok(false);
        }
        self.atlas
            .by_scene
            .entry(scene)
            .or_default()
            .insert(profile);
        Ok(true)
    }
    pub fn link_scene(&mut self, profile: Id, scene: Id, linked: bool) -> Result<bool, TreeError> {
        if !self.is_reference(profile) || !self.is_scene(scene) {
            return Err(TreeError::Reference);
        }
        if linked {
            self.index_link(profile, scene)
        } else {
            let record = self
                .atlas
                .profiles
                .get_mut(&profile)
                .ok_or(TreeError::Missing)?;
            if !Arc::make_mut(&mut record.scenes).remove(&scene) {
                return Ok(false);
            }
            self.atlas.unlink(profile, scene);
            Ok(true)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Kind, Location};

    #[test]
    fn links_follow_renames_reordering_trash_and_restoration() {
        let mut p = Project::new("Atlas").unwrap();
        let person = p.add(Id::RESEARCH, Kind::Text, "Vera").unwrap();
        let scene = p.add(Id::MANUSCRIPT, Kind::Text, "La isla").unwrap();
        p.set_category(person, Some(Category::Character)).unwrap();
        assert!(p.link_scene(person, scene, true).unwrap());
        assert!(!p.link_scene(person, scene, true).unwrap());
        let before = p.profile(person).unwrap().clone();
        for ids in [vec![scene], vec![person], vec![scene, person]] {
            assert_eq!(p.affected_links(&ids.into_iter().collect()), 1);
        }
        p.rename(person, "Vera Solís").unwrap();
        p.relocate(scene, Location::end(Id::TRASH)).unwrap();
        assert!(p.profiles_for(scene).next().is_none());
        assert!(p.link_scene(person, scene, false).is_err());
        p.restore(scene).unwrap();
        assert_eq!(p.profiles_for(scene).collect::<Vec<_>>(), [person]);
        p.relocate(person, Location::end(Id::TRASH)).unwrap();
        assert_eq!(p.visible_profiles().count(), 0);
        assert_eq!(p.profiles_for(scene).count(), 0);
        p.restore(person).unwrap();
        assert_eq!(p.profiles_for(scene).count(), 1);
        p.relocate(scene, Location::end(Id::TRASH)).unwrap();
        p.empty_trash();
        assert!(p.profile(person).unwrap().scenes().is_empty());
        assert!(before.scenes().contains(&scene));
    }

    #[test]
    fn a_profile_keeps_private_text_in_research_and_can_be_detached_without_deletion() {
        let mut p = Project::new("Atlas").unwrap();
        let group = p.add(Id::RESEARCH, Kind::Folder, "Isla").unwrap();
        let note = p.add(group, Kind::Text, "El muelle").unwrap();
        let scene = p.add(Id::MANUSCRIPT, Kind::Text, "La llegada").unwrap();
        assert!(p.set_category(group, Some(Category::Place)).is_err());
        assert!(p.set_category(scene, Some(Category::Place)).is_err());
        p.set_category(note, Some(Category::Place)).unwrap();
        p.link_scene(note, scene, true).unwrap();
        assert_eq!(
            p.relocate(group, Location::end(Id::MANUSCRIPT)),
            Err(TreeError::PrivateProfile)
        );
        p.relocate(note, Location::end(Id::TRASH)).unwrap();
        p.relocate(group, Location::end(Id::TRASH)).unwrap();
        p.purge(group).unwrap();
        p.restore(note).unwrap();
        assert!(p.is_reference(note));
        assert!(p.set_category(note, None).unwrap());
        assert!(p.node(note).is_some());
        assert_eq!(p.profiles_for(scene).count(), 0);
        p.relocate(note, Location::end(Id::MANUSCRIPT)).unwrap();
    }
}
