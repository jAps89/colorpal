use thiserror::Error;

use crate::{
    ColorOrClear, ColorPack, ColorPackSelectionPolicy, ContainerMetadata, ObjectCatalog, Palette,
    TextObject, ValidationError,
};

pub const DEFAULT_CONTAINER_ID: &str = "default";
pub const DEFAULT_CONTAINER_NAME: &str = "default";

#[derive(Debug, Error, PartialEq, Eq)]
pub enum CatalogError {
    #[error("invalid color entry `{value}`")]
    InvalidColorEntry { value: String },
    #[error("invalid RGB tuple `{value}`")]
    InvalidRgbTuple { value: String },
    #[error("invalid hex color `{value}`")]
    InvalidHexColor { value: String },
    #[error("palette `{name}` not found")]
    PaletteNotFound { name: String },
    #[error("colorpack `{name}` not found")]
    ColorPackNotFound { name: String },
    #[error("text object `{name}` not found")]
    TextObjectNotFound { name: String },
    #[error("colorpack palette reference `{palette_name}` does not exist")]
    MissingPaletteReference { palette_name: String },
    #[error(transparent)]
    Validation(#[from] ValidationError),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedColorPackStyle {
    pub fg_sequence: Option<Vec<ColorOrClear>>,
    pub bg_sequence: Option<Vec<ColorOrClear>>,
}

pub fn parse_color_entry(value: &str) -> Result<ColorOrClear, CatalogError> {
    if value == "X" {
        return Ok(ColorOrClear::Clear);
    }

    if let Some(hex) = value.strip_prefix('#') {
        if hex.len() != 6 || !hex.chars().all(|ch| ch.is_ascii_hexdigit()) {
            return Err(CatalogError::InvalidHexColor {
                value: value.to_string(),
            });
        }

        let red =
            u8::from_str_radix(&hex[0..2], 16).map_err(|_| CatalogError::InvalidHexColor {
                value: value.to_string(),
            })?;
        let green =
            u8::from_str_radix(&hex[2..4], 16).map_err(|_| CatalogError::InvalidHexColor {
                value: value.to_string(),
            })?;
        let blue =
            u8::from_str_radix(&hex[4..6], 16).map_err(|_| CatalogError::InvalidHexColor {
                value: value.to_string(),
            })?;
        return Ok(ColorOrClear::Rgb(red, green, blue));
    }

    if value.contains(',') {
        let parts = value.split(',').collect::<Vec<_>>();
        if parts.len() != 3 {
            return Err(CatalogError::InvalidRgbTuple {
                value: value.to_string(),
            });
        }

        let components = parts
            .iter()
            .map(|part| {
                part.parse::<u8>()
                    .map_err(|_| CatalogError::InvalidRgbTuple {
                        value: value.to_string(),
                    })
            })
            .collect::<Result<Vec<_>, _>>()?;

        return Ok(ColorOrClear::Rgb(
            components[0],
            components[1],
            components[2],
        ));
    }

    Err(CatalogError::InvalidColorEntry {
        value: value.to_string(),
    })
}

pub fn parse_color_sequence(values: &[String]) -> Result<Vec<ColorOrClear>, CatalogError> {
    values
        .iter()
        .map(|value| parse_color_entry(value))
        .collect::<Result<Vec<_>, _>>()
}

pub fn ensure_default_containers(object_catalog: &mut ObjectCatalog) {
    ensure_default_container(&mut object_catalog.palette_containers);
    ensure_default_container(&mut object_catalog.color_pack_containers);
    ensure_default_container(&mut object_catalog.text_object_containers);
    ensure_default_container(&mut object_catalog.grid_object_containers);
}

pub fn list_palette_names(object_catalog: &ObjectCatalog) -> Vec<String> {
    let mut names = object_catalog
        .palettes
        .iter()
        .map(|palette| palette.name.clone())
        .collect::<Vec<_>>();
    names.sort();
    names
}

pub fn get_palette<'a>(
    object_catalog: &'a ObjectCatalog,
    name: &str,
) -> Result<&'a Palette, CatalogError> {
    object_catalog
        .palettes
        .iter()
        .find(|palette| palette.name == name)
        .ok_or_else(|| CatalogError::PaletteNotFound {
            name: name.to_string(),
        })
}

pub fn save_palette(
    object_catalog: &mut ObjectCatalog,
    name: &str,
    fg_sequence: Option<Vec<ColorOrClear>>,
    bg_sequence: Option<Vec<ColorOrClear>>,
) -> Result<(), CatalogError> {
    ensure_default_containers(object_catalog);

    let palette = Palette {
        id: name.to_string(),
        name: name.to_string(),
        fg_sequence,
        bg_sequence,
    };
    palette.validate()?;

    if let Some(existing) = object_catalog
        .palettes
        .iter_mut()
        .find(|existing| existing.name == name)
    {
        *existing = palette;
    } else {
        object_catalog.palettes.push(palette);
    }

    Ok(())
}

pub fn delete_palette(object_catalog: &mut ObjectCatalog, name: &str) -> Result<(), CatalogError> {
    let before = object_catalog.palettes.len();
    object_catalog
        .palettes
        .retain(|palette| palette.name != name);
    if object_catalog.palettes.len() == before {
        return Err(CatalogError::PaletteNotFound {
            name: name.to_string(),
        });
    }
    Ok(())
}

pub fn list_color_pack_names(object_catalog: &ObjectCatalog) -> Vec<String> {
    let mut names = object_catalog
        .color_packs
        .iter()
        .map(|color_pack| color_pack.name.clone())
        .collect::<Vec<_>>();
    names.sort();
    names
}

pub fn get_color_pack<'a>(
    object_catalog: &'a ObjectCatalog,
    name: &str,
) -> Result<&'a ColorPack, CatalogError> {
    get_color_pack_by_ref(object_catalog, name).ok_or_else(|| CatalogError::ColorPackNotFound {
        name: name.to_string(),
    })
}

pub fn get_color_pack_by_ref<'a>(
    object_catalog: &'a ObjectCatalog,
    reference: &str,
) -> Option<&'a ColorPack> {
    object_catalog
        .color_packs
        .iter()
        .find(|color_pack| color_pack.name == reference || color_pack.id == reference)
}

pub fn get_text_object<'a>(
    object_catalog: &'a ObjectCatalog,
    name: &str,
) -> Result<&'a TextObject, CatalogError> {
    object_catalog
        .text_objects
        .iter()
        .find(|text_object| text_object.name == name || text_object.id == name)
        .ok_or_else(|| CatalogError::TextObjectNotFound {
            name: name.to_string(),
        })
}

pub fn list_text_object_names(object_catalog: &ObjectCatalog) -> Vec<String> {
    let mut names = object_catalog
        .text_objects
        .iter()
        .map(|text_object| text_object.name.clone())
        .collect::<Vec<_>>();
    names.sort();
    names
}

pub fn save_text_object(
    object_catalog: &mut ObjectCatalog,
    text_object: TextObject,
) -> Result<(), CatalogError> {
    ensure_default_containers(object_catalog);

    if let Some(color_pack_ref) = text_object.color_packs.first()
        && get_color_pack_by_ref(object_catalog, &color_pack_ref.id).is_none()
    {
        return Err(CatalogError::ColorPackNotFound {
            name: color_pack_ref.id.clone(),
        });
    }

    if let Some(existing) = object_catalog
        .text_objects
        .iter_mut()
        .find(|existing| existing.name == text_object.name || existing.id == text_object.id)
    {
        *existing = text_object;
    } else {
        object_catalog.text_objects.push(text_object);
    }

    Ok(())
}

pub fn delete_text_object(
    object_catalog: &mut ObjectCatalog,
    name: &str,
) -> Result<(), CatalogError> {
    let before = object_catalog.text_objects.len();
    object_catalog
        .text_objects
        .retain(|text_object| text_object.name != name && text_object.id != name);
    if object_catalog.text_objects.len() == before {
        return Err(CatalogError::TextObjectNotFound {
            name: name.to_string(),
        });
    }
    Ok(())
}

pub fn save_color_pack(
    object_catalog: &mut ObjectCatalog,
    name: &str,
    fg_palette_name: Option<&str>,
    bg_palette_name: Option<&str>,
) -> Result<(), CatalogError> {
    ensure_default_containers(object_catalog);

    if let Some(fg_palette_name) = fg_palette_name
        && !object_catalog
            .palettes
            .iter()
            .any(|palette| palette.name == fg_palette_name)
    {
        return Err(CatalogError::MissingPaletteReference {
            palette_name: fg_palette_name.to_string(),
        });
    }

    if let Some(bg_palette_name) = bg_palette_name
        && !object_catalog
            .palettes
            .iter()
            .any(|palette| palette.name == bg_palette_name)
    {
        return Err(CatalogError::MissingPaletteReference {
            palette_name: bg_palette_name.to_string(),
        });
    }

    let color_pack = ColorPack {
        id: name.to_string(),
        name: name.to_string(),
        palette_ref: None,
        fg_palette_ref: fg_palette_name.map(str::to_string),
        bg_palette_ref: bg_palette_name.map(str::to_string),
        selection_policy: Some(ColorPackSelectionPolicy::Static),
        interpolation_policy: None,
    };
    color_pack.validate()?;

    if let Some(existing) = object_catalog
        .color_packs
        .iter_mut()
        .find(|existing| existing.name == name)
    {
        *existing = color_pack;
    } else {
        object_catalog.color_packs.push(color_pack);
    }

    Ok(())
}

pub fn delete_color_pack(
    object_catalog: &mut ObjectCatalog,
    name: &str,
) -> Result<(), CatalogError> {
    let before = object_catalog.color_packs.len();
    object_catalog
        .color_packs
        .retain(|color_pack| color_pack.name != name);
    if object_catalog.color_packs.len() == before {
        return Err(CatalogError::ColorPackNotFound {
            name: name.to_string(),
        });
    }
    Ok(())
}

pub fn resolve_color_pack_style(
    object_catalog: &ObjectCatalog,
    name: &str,
) -> Result<ResolvedColorPackStyle, CatalogError> {
    let color_pack = get_color_pack(object_catalog, name)?;

    let shared_palette = color_pack
        .palette_ref
        .as_deref()
        .map(|palette_name| get_palette(object_catalog, palette_name))
        .transpose()?;
    let fg_palette = color_pack
        .fg_palette_ref
        .as_deref()
        .map(|palette_name| get_palette(object_catalog, palette_name))
        .transpose()?;
    let bg_palette = color_pack
        .bg_palette_ref
        .as_deref()
        .map(|palette_name| get_palette(object_catalog, palette_name))
        .transpose()?;

    Ok(ResolvedColorPackStyle {
        fg_sequence: fg_palette
            .and_then(fg_sequence)
            .or_else(|| shared_palette.and_then(fg_sequence)),
        bg_sequence: bg_palette
            .and_then(bg_sequence)
            .or_else(|| shared_palette.and_then(bg_sequence)),
    })
}

fn ensure_default_container(containers: &mut Vec<ContainerMetadata>) {
    if containers
        .iter()
        .any(|container| container.id == DEFAULT_CONTAINER_ID)
    {
        return;
    }

    containers.push(ContainerMetadata {
        id: DEFAULT_CONTAINER_ID.to_string(),
        name: DEFAULT_CONTAINER_NAME.to_string(),
    });
}

fn fg_sequence(palette: &Palette) -> Option<Vec<ColorOrClear>> {
    palette
        .fg_sequence
        .clone()
        .filter(|sequence| !sequence.is_empty())
}

fn bg_sequence(palette: &Palette) -> Option<Vec<ColorOrClear>> {
    palette
        .bg_sequence
        .clone()
        .filter(|sequence| !sequence.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_color_accepts_clear_and_rgb_forms() {
        assert_eq!(parse_color_entry("X"), Ok(ColorOrClear::Clear));
        assert_eq!(
            parse_color_entry("#112233"),
            Ok(ColorOrClear::Rgb(0x11, 0x22, 0x33))
        );
        assert_eq!(parse_color_entry("1,2,3"), Ok(ColorOrClear::Rgb(1, 2, 3)));
    }

    #[test]
    fn parse_color_rejects_invalid_values() {
        assert_eq!(
            parse_color_entry("#123"),
            Err(CatalogError::InvalidHexColor {
                value: "#123".to_string()
            })
        );
        assert_eq!(
            parse_color_entry("1,2,999"),
            Err(CatalogError::InvalidRgbTuple {
                value: "1,2,999".to_string()
            })
        );
    }

    #[test]
    fn resolves_colorpack_style_from_referenced_palettes() {
        let mut object_catalog = ObjectCatalog::default();
        save_palette(
            &mut object_catalog,
            "fg",
            Some(vec![ColorOrClear::Rgb(1, 2, 3), ColorOrClear::Clear]),
            None,
        )
        .expect("save fg palette");
        save_palette(
            &mut object_catalog,
            "bg",
            None,
            Some(vec![ColorOrClear::Clear]),
        )
        .expect("save bg palette");
        save_color_pack(&mut object_catalog, "mix", Some("fg"), Some("bg"))
            .expect("save colorpack");

        let style = resolve_color_pack_style(&object_catalog, "mix").expect("resolve style");

        assert_eq!(
            style,
            ResolvedColorPackStyle {
                fg_sequence: Some(vec![ColorOrClear::Rgb(1, 2, 3), ColorOrClear::Clear]),
                bg_sequence: Some(vec![ColorOrClear::Clear])
            }
        );
    }

    #[test]
    fn finds_colorpack_by_id_reference() {
        let object_catalog = ObjectCatalog {
            color_packs: vec![ColorPack {
                id: "cp-1".to_string(),
                name: "warm".to_string(),
                palette_ref: None,
                fg_palette_ref: Some("fg".to_string()),
                bg_palette_ref: None,
                selection_policy: Some(ColorPackSelectionPolicy::Static),
                interpolation_policy: None,
            }],
            ..ObjectCatalog::default()
        };

        let color_pack = get_color_pack(&object_catalog, "cp-1").expect("color pack by id");

        assert_eq!(color_pack.name, "warm");
    }

    #[test]
    fn saves_lists_and_deletes_text_objects() {
        let mut object_catalog = ObjectCatalog {
            color_packs: vec![ColorPack {
                id: "cp-1".to_string(),
                name: "warm".to_string(),
                palette_ref: None,
                fg_palette_ref: Some("fg".to_string()),
                bg_palette_ref: None,
                selection_policy: Some(ColorPackSelectionPolicy::Static),
                interpolation_policy: None,
            }],
            ..ObjectCatalog::default()
        };

        save_text_object(
            &mut object_catalog,
            TextObject {
                id: "txt-1".to_string(),
                name: "hello".to_string(),
                text: "Hello".to_string(),
                refs: Vec::new(),
                scopes: Vec::new(),
                color_packs: vec![crate::ColorPackRef {
                    id: "cp-1".to_string(),
                }],
                color_pack_selection_policy: ColorPackSelectionPolicy::Static,
                grid_bindings: Vec::new(),
                grid_subtrees: Vec::new(),
                overflow_policy: crate::OverflowMode::Clip,
                render_policy: crate::RenderPolicy::default(),
                run_spec: None,
                spawn_rules: Vec::new(),
                actions: Vec::new(),
            },
        )
        .expect("save text object");

        assert_eq!(list_text_object_names(&object_catalog), vec!["hello"]);
        assert_eq!(
            get_text_object(&object_catalog, "txt-1")
                .expect("get text object by id")
                .name,
            "hello"
        );

        delete_text_object(&mut object_catalog, "hello").expect("delete text object");
        assert!(object_catalog.text_objects.is_empty());
    }
}
