use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CartographyGeometry {
    positions: Vec<(Uuid, (f32, f32))>,
    #[serde(default)]
    sizes: Vec<(Uuid, f32)>,
    #[serde(default)]
    size_by_degree: bool,
    #[serde(default)]
    size_by_importance: bool,
    #[serde(default)]
    importance_metric: String,
    #[serde(default)]
    sprites: Vec<(Uuid, String)>,
    #[serde(default)]
    sprite_hulls: Vec<(Uuid, Vec<(f32, f32)>)>,
    #[serde(default)]
    materials: Vec<(Uuid, (f32, f32, f32))>,
    #[serde(default)]
    faces: Vec<(Uuid, String)>,
    #[serde(default)]
    seed: Option<Vec<(Uuid, (f32, f32))>>,
    #[serde(default)]
    regions: Vec<SavedRegion>,
    #[serde(default)]
    mosaic: Option<SavedMosaic>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedMosaic {
    pub group_of: Vec<(Uuid, String)>,
    pub group_order: Vec<String>,
    pub member_order: Vec<Uuid>,
    pub scale: Vec<(Uuid, f32)>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SavedRegion {
    pub contour: Vec<(f32, f32)>,
    pub label: Option<String>,
    pub members: Vec<Uuid>,
}

impl CartographyGeometry {
    pub fn from_positions(positions: impl IntoIterator<Item = (Uuid, (f32, f32))>) -> Self {
        Self {
            positions: positions.into_iter().collect(),
            ..Self::default()
        }
    }

    pub fn with_sizes(mut self, sizes: impl IntoIterator<Item = (Uuid, f32)>) -> Self {
        self.sizes = sizes.into_iter().collect();
        self
    }

    pub fn with_size_by_importance(mut self, on: bool) -> Self {
        self.size_by_importance = on;
        self
    }

    pub fn with_importance_metric(mut self, code: impl Into<String>) -> Self {
        self.importance_metric = code.into();
        self
    }

    pub fn with_size_by_degree(mut self, on: bool) -> Self {
        self.size_by_degree = on;
        self
    }

    pub fn with_sprites(mut self, sprites: impl IntoIterator<Item = (Uuid, String)>) -> Self {
        self.sprites = sprites.into_iter().collect();
        self
    }

    pub fn with_sprite_hulls(
        mut self,
        hulls: impl IntoIterator<Item = (Uuid, Vec<(f32, f32)>)>,
    ) -> Self {
        self.sprite_hulls = hulls.into_iter().collect();
        self
    }

    pub fn with_materials(
        mut self,
        materials: impl IntoIterator<Item = (Uuid, (f32, f32, f32))>,
    ) -> Self {
        self.materials = materials.into_iter().collect();
        self
    }

    pub fn with_faces(mut self, faces: impl IntoIterator<Item = (Uuid, String)>) -> Self {
        self.faces = faces.into_iter().collect();
        self
    }

    pub fn iter(&self) -> impl Iterator<Item = (Uuid, (f32, f32))> + '_ {
        self.positions.iter().copied()
    }

    pub fn size_iter(&self) -> impl Iterator<Item = (Uuid, f32)> + '_ {
        self.sizes.iter().copied()
    }

    pub fn size_by_degree(&self) -> bool {
        self.size_by_degree
    }

    pub fn size_by_importance(&self) -> bool {
        self.size_by_importance
    }

    pub fn importance_metric(&self) -> &str {
        &self.importance_metric
    }

    pub fn sprite_iter(&self) -> impl Iterator<Item = (Uuid, &str)> + '_ {
        self.sprites.iter().map(|(m, uri)| (*m, uri.as_str()))
    }

    pub fn sprite_hull_iter(&self) -> impl Iterator<Item = (Uuid, Vec<(f32, f32)>)> + '_ {
        self.sprite_hulls.iter().map(|(m, h)| (*m, h.clone()))
    }

    pub fn material_iter(&self) -> impl Iterator<Item = (Uuid, (f32, f32, f32))> + '_ {
        self.materials.iter().map(|(m, mat)| (*m, *mat))
    }

    pub fn face_iter(&self) -> impl Iterator<Item = (Uuid, &str)> + '_ {
        self.faces.iter().map(|(m, code)| (*m, code.as_str()))
    }

    pub fn with_seed(mut self, seed: Option<impl IntoIterator<Item = (Uuid, (f32, f32))>>) -> Self {
        self.seed = seed.map(|seed| seed.into_iter().collect());
        self
    }

    pub fn seed(&self) -> Option<&[(Uuid, (f32, f32))]> {
        self.seed.as_deref()
    }

    pub fn with_regions(mut self, regions: impl IntoIterator<Item = SavedRegion>) -> Self {
        self.regions = regions.into_iter().collect();
        self
    }

    pub fn regions(&self) -> &[SavedRegion] {
        &self.regions
    }

    pub fn with_mosaic(mut self, mosaic: Option<SavedMosaic>) -> Self {
        self.mosaic = mosaic;
        self
    }

    pub fn mosaic(&self) -> Option<&SavedMosaic> {
        self.mosaic.as_ref()
    }

    pub fn retaining_members(mut self, keep: impl Fn(&Uuid) -> bool) -> Self {
        self.retain_members(keep);
        self
    }

    pub fn retain_members(&mut self, keep: impl Fn(&Uuid) -> bool) {
        self.positions.retain(|(id, _)| keep(id));
        self.sizes.retain(|(id, _)| keep(id));
        self.sprites.retain(|(id, _)| keep(id));
        self.sprite_hulls.retain(|(id, _)| keep(id));
        self.materials.retain(|(id, _)| keep(id));
        self.faces.retain(|(id, _)| keep(id));
        if let Some(seed) = self.seed.as_mut() {
            seed.retain(|(id, _)| keep(id));
        }
        for region in &mut self.regions {
            region.members.retain(|id| keep(id));
        }
        if let Some(mosaic) = self.mosaic.as_mut() {
            mosaic.group_of.retain(|(id, _)| keep(id));
            mosaic.member_order.retain(|id| keep(id));
            mosaic.scale.retain(|(id, _)| keep(id));
        }
    }

    pub fn is_empty(&self) -> bool {
        self.positions.is_empty()
    }

    pub fn members(&self) -> Vec<Uuid> {
        self.positions.iter().map(|(m, _)| *m).collect()
    }

}
