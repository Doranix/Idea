use iced::advanced::layout::{self, Layout};
use iced::advanced::mouse;
use iced::advanced::overlay;
use iced::advanced::renderer::{self, Quad};
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell};
use iced::{Border, Color, Element, Event, Length, Rectangle, Shadow, Size, Vector};

/// Signature corner-reticle hover decorator ("сучасність з ноткою незвичного").
/// Draws crisp 4-corner engraved accent brackets around the wrapped element on hover.
pub struct Reticle<'a, Message, Theme = iced::Theme, Renderer = iced::Renderer> {
    content: Element<'a, Message, Theme, Renderer>,
    color: Color,
    arm_length: f32,
    thickness: f32,
    always_show: bool,
}

#[derive(Default)]
struct ReticleState {
    hovered: bool,
}

impl<'a, Message, Theme, Renderer> Reticle<'a, Message, Theme, Renderer> {
    pub fn new(content: impl Into<Element<'a, Message, Theme, Renderer>>, color: Color) -> Self {
        Self {
            content: content.into(),
            color,
            arm_length: 9.0,
            thickness: 1.5,
            always_show: false,
        }
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for Reticle<'a, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<ReticleState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(ReticleState::default())
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );

        let state = tree.state.downcast_mut::<ReticleState>();
        let now_hovered = cursor.is_over(layout.bounds());
        if now_hovered != state.hovered {
            state.hovered = now_hovered;
            shell.request_redraw();
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );

        let bounds = layout.bounds();
        let show = self.always_show || cursor.is_over(bounds);
        if !show || bounds.width < 12.0 || bounds.height < 12.0 {
            return;
        }

        let len = self
            .arm_length
            .min(bounds.width * 0.35)
            .min(bounds.height * 0.35);
        let t = self.thickness;
        let col = self.color;

        let corners = [
            // Top-Left
            Rectangle::new(bounds.position(), Size::new(len, t)),
            Rectangle::new(bounds.position(), Size::new(t, len)),
            // Top-Right
            Rectangle::new(
                iced::Point::new(bounds.x + bounds.width - len, bounds.y),
                Size::new(len, t),
            ),
            Rectangle::new(
                iced::Point::new(bounds.x + bounds.width - t, bounds.y),
                Size::new(t, len),
            ),
            // Bottom-Left
            Rectangle::new(
                iced::Point::new(bounds.x, bounds.y + bounds.height - t),
                Size::new(len, t),
            ),
            Rectangle::new(
                iced::Point::new(bounds.x, bounds.y + bounds.height - len),
                Size::new(t, len),
            ),
            // Bottom-Right
            Rectangle::new(
                iced::Point::new(bounds.x + bounds.width - len, bounds.y + bounds.height - t),
                Size::new(len, t),
            ),
            Rectangle::new(
                iced::Point::new(bounds.x + bounds.width - t, bounds.y + bounds.height - len),
                Size::new(t, len),
            ),
        ];

        for rect in corners {
            renderer.fill_quad(
                Quad {
                    bounds: rect,
                    border: Border::default(),
                    shadow: Shadow::default(),
                    snap: true,
                },
                col,
            );
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'a, Message, Theme, Renderer> From<Reticle<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(r: Reticle<'a, Message, Theme, Renderer>) -> Self {
        Element::new(r)
    }
}

pub fn reticle<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
    color: Color,
) -> Element<'a, Message> {
    Reticle::new(content, color).into()
}
