//! Texto de Inkora: las fuentes disponibles, la maquetación (horizontal y
//! vertical) y el dibujo de las capas de texto.
//!
//! Las fuentes salen de tres sitios: las que trae Inkora (carpeta `fuentes`
//! junto al ejecutable), las instaladas en el sistema y las propias del
//! usuario (las que añade o descarga de Google Fonts, en su carpeta de
//! ajustes). El texto se maqueta con `cosmic-text` (formas, ligaduras,
//! sustitución de fuentes para japonés o coreano) y se dibuja con `swash`.

mod dibujo;
mod fuentes;
mod globo;
pub mod google;
mod maqueta;

pub use dibujo::{Lienzo, dibujar, muestra};
pub use fuentes::{Familia, Fuentes, Origen};
pub use globo::{GeometriaGlobo, geometria as geometria_globo};
pub use maqueta::{Glifo, Linea, Maqueta, maquetar};

/// Categorías de las familias, en el orden del selector.
pub const CATEGORIAS: &[&str] = &[
    "Cómic y bocadillos",
    "Onomatopeyas y efectos",
    "Japonesa (manga)",
    "Coreana (webtoon)",
    "Manuscrita",
    "Caligrafía",
    "Sin serifa",
    "Con serifa",
    "Rótulos",
    "Retro y píxel",
    "Monoespaciada",
    "Fantasía y época",
    CATEGORIA_PROPIAS,
    CATEGORIA_SISTEMA,
];

pub const CATEGORIA_PROPIAS: &str = "Mis fuentes";
pub const CATEGORIA_SISTEMA: &str = "Instaladas en el sistema";

#[cfg(test)]
mod tests;
