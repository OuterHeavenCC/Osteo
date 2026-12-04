//! Le dévoilement : un élément qui apparaît en « grandissant » en hauteur.
//!
//! `reveal(contenu, t, ancrage)` dispose le contenu à sa taille naturelle,
//! mais ne déclare que `hauteur × t` à son parent et coupe ce qui dépasse.
//! À `t = 0` il ne prend aucune place ; à `t = 1` il est identique au contenu.
//! La page autour se décale donc en douceur, sans barre de défilement en
//! plus (c'est la vraie hauteur qui change, pas un calque par-dessus).
//!
//! Avec `Anchor::Bottom`, c'est le bas du contenu qui apparaît d'abord (le
//! menu du praticien « pousse » depuis l'avatar, en bas de l'écran).
//!
//! Le même fichier contient le voile (`veil`) des fondus : il dessine le
//! contenu tel quel, puis par-dessus un rectangle de couleur semi-transparente
//! aux bords exacts du contenu.
//!
//! Ce sont des widgets « maison » : ils implémentent le trait `Widget`
//! d'Iced en déléguant presque tout au contenu, sauf la taille et le dessin.

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::widget::{self, Tree, Widget};
use iced::advanced::{Clipboard, Shell, overlay};
use iced::{Border, Color, Element, Event, Length, Rectangle, Size, Vector, mouse};

/// Quel bord du contenu reste fixe pendant le dévoilement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anchor {
    /// Le haut est visible d'abord (le contenu « descend »).
    Top,
    /// Le bas est visible d'abord (le contenu « monte »).
    Bottom,
}

pub struct Reveal<'a, M> {
    content: Element<'a, M>,
    t: f32,
    anchor: Anchor,
}

/// Affiche `hauteur naturelle × t` de `content`, coupé.
pub fn reveal<'a, M: 'a>(
    content: impl Into<Element<'a, M>>,
    t: f32,
    anchor: Anchor,
) -> Reveal<'a, M> {
    Reveal {
        content: content.into(),
        t: t.clamp(0.0, 1.0),
        anchor,
    }
}

impl<M> Reveal<'_, M> {
    /// Décalage vertical du contenu dans la zone visible.
    fn shift(&self, full: f32, shown: f32) -> f32 {
        match self.anchor {
            Anchor::Top => 0.0,
            Anchor::Bottom => shown - full,
        }
    }
}

impl<M> Widget<M, iced::Theme, iced::Renderer> for Reveal<'_, M> {
    fn tag(&self) -> widget::tree::Tag {
        self.content.as_widget().tag()
    }

    fn state(&self) -> widget::tree::State {
        self.content.as_widget().state()
    }

    fn children(&self) -> Vec<Tree> {
        self.content.as_widget().children()
    }

    fn diff(&self, tree: &mut Tree) {
        self.content.as_widget().diff(tree);
    }

    fn size(&self) -> Size<Length> {
        let size = self.content.as_widget().size();
        Size {
            width: size.width,
            height: Length::Shrink,
        }
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        // Le contenu à sa hauteur naturelle (sans limite de hauteur).
        let free = layout::Limits::new(
            Size::new(limits.min().width, 0.0),
            Size::new(limits.max().width, f32::INFINITY),
        );
        let child = self.content.as_widget_mut().layout(tree, renderer, &free);
        let full = child.size();
        let shown = full.height * self.t;
        let child = child.move_to(iced::Point::new(0.0, self.shift(full.height, shown)));
        layout::Node::with_children(Size::new(full.width, shown), vec![child])
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn widget::Operation,
    ) {
        if let Some(child) = layout.children().next() {
            self.content
                .as_widget_mut()
                .operate(tree, child, renderer, operation);
        }
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        let Some(child) = layout.children().next() else {
            return;
        };
        // Le pointeur ne compte que sur la partie visible.
        let cursor = match cursor.position() {
            Some(p) if !layout.bounds().contains(p) => cursor.levitate(),
            _ => cursor,
        };
        self.content.as_widget_mut().update(
            tree, event, child, cursor, renderer, clipboard, shell, viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        let Some(child) = layout.children().next() else {
            return mouse::Interaction::None;
        };
        if !cursor.is_over(layout.bounds()) {
            return mouse::Interaction::None;
        }
        self.content
            .as_widget()
            .mouse_interaction(tree, child, cursor, viewport, renderer)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        use iced::advanced::Renderer as _;
        let bounds = layout.bounds();
        let Some(child) = layout.children().next() else {
            return;
        };
        if bounds.height <= 0.0 {
            return;
        }
        let Some(clip) = bounds.intersection(viewport) else {
            return;
        };
        if self.t >= 1.0 {
            self.content
                .as_widget()
                .draw(tree, renderer, theme, style, child, cursor, viewport);
            return;
        }
        renderer.with_layer(clip, |renderer| {
            self.content
                .as_widget()
                .draw(tree, renderer, theme, style, child, cursor, &clip);
        });
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &iced::Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, iced::Theme, iced::Renderer>> {
        let child = layout.children().next()?;
        self.content
            .as_widget_mut()
            .overlay(tree, child, renderer, viewport, translation)
    }
}

impl<'a, M: 'a> From<Reveal<'a, M>> for Element<'a, M> {
    fn from(reveal: Reveal<'a, M>) -> Self {
        Element::new(reveal)
    }
}

// ───────────────────────────── Voile ─────────────────────────────

pub struct Veil<'a, M> {
    content: Element<'a, M>,
    color: Color,
    radius: f32,
}

/// Dessine `content`, puis un voile `color` (avec son alpha) par-dessus,
/// aux bords exacts du contenu. Taille et événements : ceux du contenu.
pub fn veil<'a, M: 'a>(
    content: impl Into<Element<'a, M>>,
    color: Color,
    radius: f32,
) -> Veil<'a, M> {
    Veil {
        content: content.into(),
        color,
        radius,
    }
}

impl<M> Widget<M, iced::Theme, iced::Renderer> for Veil<'_, M> {
    fn tag(&self) -> widget::tree::Tag {
        self.content.as_widget().tag()
    }

    fn state(&self) -> widget::tree::State {
        self.content.as_widget().state()
    }

    fn children(&self) -> Vec<Tree> {
        self.content.as_widget().children()
    }

    fn diff(&self, tree: &mut Tree) {
        self.content.as_widget().diff(tree);
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content.as_widget_mut().layout(tree, renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn widget::Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(tree, layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        self.content.as_widget_mut().update(
            tree, event, layout, cursor, renderer, clipboard, shell, viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        self.content
            .as_widget()
            .mouse_interaction(tree, layout, cursor, viewport, renderer)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        use iced::advanced::Renderer as _;
        self.content
            .as_widget()
            .draw(tree, renderer, theme, style, layout, cursor, viewport);
        if self.color.a <= 0.0 {
            return;
        }
        // Un calque à part : dans un même calque, Iced dessine les textes
        // après les rectangles, et le voile passerait sous le texte.
        // Le calque est limité à la zone visible (`viewport`) : dans un
        // dévoilement, le voile ne doit pas déborder de la découpe.
        let bounds = layout.bounds();
        let Some(area) = bounds.intersection(viewport) else {
            return;
        };
        renderer.with_layer(area, |renderer| {
            renderer.fill_quad(
                renderer::Quad {
                    bounds,
                    border: Border::default().rounded(self.radius),
                    ..renderer::Quad::default()
                },
                self.color,
            );
        });
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &iced::Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, iced::Theme, iced::Renderer>> {
        self.content
            .as_widget_mut()
            .overlay(tree, layout, renderer, viewport, translation)
    }
}

impl<'a, M: 'a> From<Veil<'a, M>> for Element<'a, M> {
    fn from(veil: Veil<'a, M>) -> Self {
        Element::new(veil)
    }
}
