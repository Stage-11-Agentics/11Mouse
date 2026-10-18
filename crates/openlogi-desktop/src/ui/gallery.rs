//! Debug-only gallery for reviewing shared controls without app runtime state.

use gpui::{
    App, AppContext as _, Bounds, ClickEvent, Context, ElementId, FontWeight, InteractiveElement,
    IntoElement, ParentElement, Render, Role, SharedString, Size, Styled, Window, WindowBounds,
    WindowOptions, div, prelude::FluentBuilder as _, px, rems,
};
use gpui_base::Button as BaseButton;
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Root, Selectable as _, Theme, ThemeMode,
    ThemeRegistry, h_flex, scroll::ScrollableElement as _, slider::Slider, v_flex,
};
use openlogi_core::brand::APP_ID;
use openlogi_core::config::UiScale;
use openlogi_core::device::{BatteryInfo, BatteryLevel, BatteryStatus};

use super::battery::BatteryIndicator;
use super::carousel::Carousel;
use super::choice_card::ChoiceCard;
use super::commit_slider::{CommitSlider, SliderRange};
use super::components::{MenuRow, PanelCard, PresetChip, ProfileTab, Toggle};
use super::dsm;
use super::theme::{
    self, ContentWidth, OPENLOGI_DARK, OPENLOGI_LIGHT, Palette, SelectableStyle as _, StatusMark,
    Typography as _,
};

const TITLE: &str = "OpenLogi Component Gallery";

/// Run the isolated development gallery application.
pub(crate) fn run() {
    let app = gpui_platform::application().with_assets(crate::app_assets::AppAssets);
    app.run(|cx| {
        gpui_component::init(cx);
        theme::register_builtin_themes(cx);
        install_openlogi_themes(cx);

        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();

        let bounds = Bounds::centered(None, Size::new(px(1100.), px(800.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(Size::new(px(760.), px(600.))),
            app_id: Some(APP_ID.into()),
            titlebar: Some(crate::windows::titlebar_options(TITLE)),
            ..WindowOptions::default()
        };
        let opened = cx.open_window(options, |window, cx| {
            theme::apply_scale(window, UiScale::Normal);
            let view = cx.new(ComponentGallery::new);
            cx.new(|cx| Root::new(view, window, cx).bg(cx.theme().background))
        });

        match opened {
            Ok(handle) => {
                let _ = handle.update(cx, |_, window, _| window.activate_window());
                cx.activate(true);
            }
            Err(error) => {
                tracing::error!(%error, "could not open component gallery");
                cx.quit();
            }
        }
    });
}

fn install_openlogi_themes(cx: &mut App) {
    let (light, dark) = {
        let registry = ThemeRegistry::global(cx);
        (
            registry.themes().get(OPENLOGI_LIGHT).cloned(),
            registry.themes().get(OPENLOGI_DARK).cloned(),
        )
    };
    let active = Theme::global_mut(cx);
    if let Some(light) = light {
        active.light_theme = light;
    }
    if let Some(dark) = dark {
        active.dark_theme = dark;
    }
    Theme::change(ThemeMode::Light, None, cx);
}

struct ComponentGallery {
    mode: ThemeMode,
    scale: UiScale,
    choice_selected: usize,
    toggle_selected: bool,
    menu_selected: usize,
    profile_selected: usize,
    preset_selected: bool,
    carousel_selected: usize,
    segment_selected: usize,
    slider: CommitSlider<u8>,
    slider_committed: u8,
}

/// The appearance modes the toolbar switches between, in segment order.
const MODES: [ThemeMode; 2] = [ThemeMode::Light, ThemeMode::Dark];

impl ComponentGallery {
    fn new(cx: &mut Context<Self>) -> Self {
        let slider_committed = 40;
        let slider = CommitSlider::new(
            SliderRange::new(0, 100),
            slider_committed,
            cx,
            |this: &mut Self, value, _| this.slider_committed = value,
        );
        Self {
            mode: ThemeMode::Light,
            scale: UiScale::Normal,
            choice_selected: 0,
            toggle_selected: true,
            menu_selected: 0,
            profile_selected: 1,
            preset_selected: true,
            carousel_selected: 1,
            segment_selected: 0,
            slider,
            slider_committed,
        }
    }

    /// The gallery's title block, with the appearance and scale switches as
    /// segmented controls on its lede line.
    fn toolbar(&self, pal: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let scale_view = cx.entity();
        let mode = self.mode;
        let scale = self.scale;
        div()
            .relative()
            .w_full()
            .px_5()
            .pt_4()
            .child(dsm::title_block(
                "DEBUG / COMPONENTS",
                "Component Gallery",
                Some("Debug-only · no config, IPC, or hardware".into()),
                pal,
            ))
            .child(
                h_flex()
                    .absolute()
                    .right(rems(1.25))
                    .bottom(px(13.))
                    .gap(px(12.))
                    .child(dsm::segmented(
                        "gallery-mode",
                        px(64.),
                        vec![
                            ("Light".into(), mode == ThemeMode::Light),
                            ("Dark".into(), mode == ThemeMode::Dark),
                        ],
                        move |index, window, cx| {
                            let Some(&mode) = MODES.get(index) else {
                                return;
                            };
                            Theme::change(mode, Some(window), cx);
                            view.update(cx, |this, cx| {
                                this.mode = mode;
                                cx.notify();
                            });
                        },
                        pal,
                    ))
                    .child(dsm::segmented(
                        "gallery-scale",
                        px(56.),
                        UiScale::ALL
                            .iter()
                            .map(|candidate| {
                                (
                                    SharedString::from(format!("{}%", candidate.percent())),
                                    *candidate == scale,
                                )
                            })
                            .collect(),
                        move |index, window, cx| {
                            let Some(&candidate) = UiScale::ALL.get(index) else {
                                return;
                            };
                            theme::apply_scale(window, candidate);
                            scale_view.update(cx, |this, cx| {
                                this.scale = candidate;
                                cx.notify();
                            });
                        },
                        pal,
                    )),
            )
    }

    fn controls(&self, pal: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        h_flex()
            .w_full()
            .items_start()
            .flex_wrap()
            .gap(px(24.))
            .child(self.choice_panel(pal, cx))
            .child(self.toggle_panel(cx))
            .child(self.menu_panel(cx))
            .child(self.profile_panel(cx))
            .child(self.preset_panel(pal, cx))
            .child(self.slider_panel(pal))
            .child(Self::battery_panel())
    }

    fn choice_panel(&self, pal: Palette, cx: &mut Context<Self>) -> gpui::Div {
        gallery_panel(
            "A",
            "ChoiceCard",
            v_flex()
                .gap(px(10.))
                .px(px(6.))
                .child(bracketed_choice(
                    "gallery-choice-active",
                    pal,
                    choice_card(
                        "gallery-choice-active",
                        "Primary choice",
                        self.choice_selected == 0,
                        pal,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.choice_selected = 0;
                        cx.notify();
                    })),
                ))
                .child(bracketed_choice(
                    "gallery-choice-secondary",
                    pal,
                    choice_card(
                        "gallery-choice-secondary",
                        "Secondary choice",
                        self.choice_selected == 1,
                        pal,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.choice_selected = 1;
                        cx.notify();
                    })),
                ))
                .child(
                    choice_card("gallery-choice-disabled", "Disabled choice", false, pal)
                        .disabled(true)
                        .text_color(pal.text_dim),
                ),
        )
    }

    fn toggle_panel(&self, cx: &mut Context<Self>) -> gpui::Div {
        gallery_panel(
            "B",
            "Toggle",
            v_flex()
                .gap_3()
                .child(
                    Toggle::new("gallery-toggle")
                        .selected(self.toggle_selected)
                        .on_change(cx.listener(|this, selected: &bool, _, cx| {
                            this.toggle_selected = *selected;
                            cx.notify();
                        })),
                )
                .child(
                    Toggle::new("gallery-toggle-disabled")
                        .selected(true)
                        .label(Some(SharedString::from("N/A")))
                        .disabled(true),
                ),
        )
    }

    fn menu_panel(&self, cx: &mut Context<Self>) -> gpui::Div {
        gallery_panel(
            "C",
            "MenuRow",
            // Rows sit 6 px in from the list edge, so their brackets fit.
            v_flex()
                .gap_1()
                .px(px(6.))
                .child(
                    MenuRow::new("gallery-menu-primary")
                        .role(Role::MenuItem)
                        .selected(self.menu_selected == 0)
                        .child("Primary action")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.menu_selected = 0;
                            cx.notify();
                        })),
                )
                .child(
                    MenuRow::new("gallery-menu-secondary")
                        .role(Role::MenuItem)
                        .selected(self.menu_selected == 1)
                        .child("Secondary action")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.menu_selected = 1;
                            cx.notify();
                        })),
                ),
        )
    }

    fn profile_panel(&self, cx: &mut Context<Self>) -> gpui::Div {
        gallery_panel(
            "D",
            "ProfileTab",
            h_flex()
                .gap(px(8.))
                .flex_wrap()
                .child(
                    ProfileTab::new("gallery-profile-default", "Default")
                        .selected(self.profile_selected == 0)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.profile_selected = 0;
                            cx.notify();
                        })),
                )
                .child(
                    ProfileTab::new("gallery-profile-custom", "Custom")
                        .selected(self.profile_selected == 1)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.profile_selected = 1;
                            cx.notify();
                        }))
                        .on_delete("gallery-profile-delete", |_, _, _| {}),
                ),
        )
    }

    fn preset_panel(&self, pal: Palette, cx: &mut Context<Self>) -> gpui::Div {
        let active = self.preset_selected;
        gallery_panel(
            "E",
            "PresetChip",
            h_flex().gap(px(8.)).child(
                PresetChip::new("gallery-preset")
                    .selected(active)
                    .child(
                        BaseButton::new("gallery-preset-apply")
                            .accessibility_label("800")
                            .h_full()
                            .px(px(6.))
                            .cursor_pointer()
                            .child("800")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.preset_selected = !this.preset_selected;
                                cx.notify();
                            })),
                    )
                    .child(
                        BaseButton::new("gallery-preset-remove")
                            .accessibility_label("Remove preset")
                            .h_full()
                            .px(px(3.))
                            .text_color(if active { pal.inv_fg } else { pal.text_muted })
                            .child(Icon::new(IconName::Close).size(px(12.))),
                    ),
            ),
        )
    }

    fn slider_panel(&self, pal: Palette) -> gpui::Div {
        gallery_panel(
            "F",
            "CommitSlider",
            v_flex()
                .gap_2()
                .child(
                    h_flex()
                        .justify_between()
                        .child(dsm::mono_label("Value", pal))
                        .child(dsm::readout(
                            format!("{}", self.slider.shown(self.slider_committed)),
                            px(44.),
                            pal,
                        )),
                )
                .child(Slider::new(self.slider.slider()).horizontal())
                .child(dsm::mono_label(
                    format!("Committed {}", self.slider_committed),
                    pal,
                )),
        )
    }

    fn battery_panel() -> gpui::Div {
        let battery = |percentage, level, status| BatteryInfo {
            percentage,
            level,
            status,
        };
        gallery_panel(
            "G",
            "BatteryIndicator",
            v_flex()
                .gap_3()
                .child(BatteryIndicator::summary(&battery(
                    78,
                    BatteryLevel::Good,
                    BatteryStatus::Discharging,
                )))
                .child(BatteryIndicator::inline(&battery(
                    100,
                    BatteryLevel::Full,
                    BatteryStatus::Full,
                )))
                .child(BatteryIndicator::inline(&battery(
                    42,
                    BatteryLevel::Good,
                    BatteryStatus::Charging,
                )))
                .child(BatteryIndicator::meta(
                    &battery(0, BatteryLevel::Unknown, BatteryStatus::Charging),
                    true,
                ))
                .child(BatteryIndicator::meta(
                    &battery(14, BatteryLevel::Low, BatteryStatus::Discharging),
                    true,
                ))
                .child(BatteryIndicator::meta(
                    &battery(14, BatteryLevel::Low, BatteryStatus::Discharging),
                    false,
                ))
                .child(BatteryIndicator::summary(&battery(
                    35,
                    BatteryLevel::Unknown,
                    BatteryStatus::Error,
                ))),
        )
    }

    /// The sheet kit itself: the parts every screen is assembled from.
    fn datasheet_panel(&self, pal: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let toggle_selected = self.toggle_selected;
        PanelCard::new(
            "Datasheet Mono",
            Icon::empty(),
            v_flex()
                .w_full()
                .gap(px(24.))
                .child(dsm::title_block(
                    "01 / SHEET",
                    "Title block",
                    Some("A placard, the title, a one-line lede, and a rule.".into()),
                    pal,
                ))
                .child(dsm::zone_label("A", "Zone label", pal))
                .child(
                    v_flex()
                        .w_full()
                        .child(dsm::sheet_row(
                            "Sheet row",
                            Some("Label and help on the left, the control on the right.".into()),
                            Toggle::new("gallery-sheet-toggle")
                                .selected(toggle_selected)
                                .on_change(cx.listener(|this, selected: &bool, _, cx| {
                                    this.toggle_selected = *selected;
                                    cx.notify();
                                })),
                            pal,
                        ))
                        .child(dsm::sheet_row_stacked(
                            "Stacked sheet row",
                            Some("A wide control under its label: a segmented control.".into()),
                            dsm::segmented(
                                "gallery-segmented",
                                px(88.),
                                ["Free spin", "Ratchet", "Auto"]
                                    .into_iter()
                                    .enumerate()
                                    .map(|(index, label)| {
                                        (SharedString::from(label), index == self.segment_selected)
                                    })
                                    .collect(),
                                move |index, _, cx| {
                                    view.update(cx, |this, cx| {
                                        this.segment_selected = index;
                                        cx.notify();
                                    });
                                },
                                pal,
                            ),
                            pal,
                        ))
                        .child(dsm::fact_row(
                            "Fact row",
                            div().text_mono().child("046D:B034"),
                            pal,
                        )),
                )
                .child(
                    h_flex()
                        .w_full()
                        .flex_wrap()
                        .items_center()
                        .gap(px(24.))
                        .child(dsm::status(StatusMark::On, "Connected", pal))
                        .child(dsm::status(StatusMark::Live, "Needs you", pal))
                        .child(dsm::status(StatusMark::Off, "Offline", pal))
                        .child(dsm::readout("16000", px(44.), pal))
                        .child(dsm::meter(16, 9, Some(9), px(6.), pal)),
                )
                .child(
                    h_flex()
                        .gap(px(12.))
                        .child(sheet_button(
                            "gallery-outline-button",
                            "Outline",
                            false,
                            pal,
                            |_, _, _| {},
                        ))
                        .child(sheet_button(
                            "gallery-primary-button",
                            "Primary",
                            true,
                            pal,
                            |_, _, _| {},
                        )),
                ),
        )
        .index("H")
    }

    fn carousel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let selected = self.carousel_selected;
        let view = cx.entity();
        div().w_full().child(
            PanelCard::new(
                "Carousel",
                Icon::empty(),
                div().w_full().h(rems(13.)).child(
                    Carousel::new("gallery-carousel", rems(12.))
                        .len(4)
                        .selected(selected)
                        .render_item(move |index, selected, _, cx| {
                            let pal = theme::palette(cx);
                            let view = view.clone();
                            dsm::bracketed(
                                format!("gallery-carousel-card:{index}"),
                                pal,
                                ChoiceCard::new(
                                    ("gallery-carousel-card", index),
                                    format!("Card {}", index + 1),
                                )
                                .selected(selected)
                                .size_full()
                                .p_3()
                                .selected_border(selected, pal)
                                .bg(pal.page)
                                .selected_fill(selected, pal)
                                .items_center()
                                .justify_center()
                                .text_body()
                                .child(format!("Card {}", index + 1))
                                .on_click(move |_, _, cx| {
                                    view.update(cx, |this, cx| {
                                        this.carousel_selected = index;
                                        cx.notify();
                                    });
                                }),
                            )
                            .size_full()
                            .into_any_element()
                        })
                        .on_select(cx.listener(|this, index: &usize, _, cx| {
                            this.carousel_selected = *index;
                            cx.notify();
                        })),
                ),
            )
            .index("I"),
        )
    }
}

impl Render for ComponentGallery {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        theme::apply_scale(window, self.scale);
        let pal = theme::palette(cx);
        v_flex()
            .size_full()
            .bg(pal.page)
            .text_color(pal.text_primary)
            .child(crate::windows::aux_title_bar(TITLE, cx))
            .child(self.toolbar(pal, cx))
            .child(
                v_flex()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .items_center()
                    .p_5()
                    .child(
                        v_flex()
                            .w_full()
                            .max_w(ContentWidth::DoubleExtraLarge.rems())
                            .gap(px(32.))
                            .child(self.datasheet_panel(pal, cx))
                            .child(self.controls(pal, cx))
                            .child(self.carousel(cx)),
                    ),
            )
    }
}

/// One component's zone in the gallery grid.
fn gallery_panel(
    index: &'static str,
    title: impl Into<SharedString>,
    content: impl IntoElement,
) -> gpui::Div {
    div()
        .w(rems(20.))
        .min_w(rems(18.))
        .flex_1()
        .child(PanelCard::new(title, Icon::empty(), content).index(index))
}

/// A selectable card: square, ruled, the chosen one inverted. The caller adds
/// brackets for a card that can be clicked ([`bracketed_choice`]).
fn choice_card(id: &'static str, label: &'static str, selected: bool, pal: Palette) -> ChoiceCard {
    ChoiceCard::new(id, label)
        .selected(selected)
        .w_full()
        .p_2()
        .selected_border(selected, pal)
        .bg(pal.page)
        .selected_fill(selected, pal)
        .focus_visible(move |style| style.border_color(pal.ink))
        .gap_1()
        // A preview strip above the label: the stacked shape the settings
        // pickers rely on.
        .child(div().h(px(6.)).bg(if selected { pal.inv_fg } else { pal.border }))
        .child(div().text_body().child(label))
}

/// Brackets around a clickable choice card while the pointer is over it.
fn bracketed_choice(id: &'static str, pal: Palette, card: ChoiceCard) -> gpui::Div {
    dsm::bracketed(format!("gallery-choice:{id}"), pal, card).w_full()
}

/// The sheet's button, as the app screens draw it: square, ruled or inverted,
/// brackets on hover.
fn sheet_button(
    id: &'static str,
    label: &'static str,
    primary: bool,
    pal: Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> gpui::Div {
    dsm::bracketed(
        format!("gallery-button:{id}"),
        pal,
        BaseButton::new(ElementId::from(id))
            .accessibility_label(label)
            .h(px(theme::CONTROL_H))
            .px(px(14.))
            .border_1()
            .border_color(if primary { pal.inv_bg } else { pal.border })
            .bg(if primary { pal.inv_bg } else { pal.page })
            .text_body()
            .font_weight(FontWeight::MEDIUM)
            .text_color(if primary {
                pal.inv_fg
            } else {
                pal.text_primary
            })
            .cursor_pointer()
            .when(!primary, |button| {
                button.focus_visible(move |style| style.border_color(pal.ink))
            })
            .child(label)
            .on_click(on_click),
    )
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;

    #[gpui::test]
    fn gallery_renders_without_application_state(cx: &mut TestAppContext) {
        cx.update(gpui_component::init);
        cx.update(theme::register_builtin_themes);
        cx.update(install_openlogi_themes);
        let (view, cx) = cx.add_window_view(|_, cx| ComponentGallery::new(cx));

        cx.update(|window, cx| window.draw(cx).clear(cx));
        view.update(cx, |gallery, cx| {
            gallery.mode = ThemeMode::Dark;
            gallery.scale = UiScale::ExtraLarge;
            cx.notify();
        });
        cx.update(|window, cx| {
            Theme::change(ThemeMode::Dark, Some(window), cx);
            window.draw(cx).clear(cx);
        });
    }
}
