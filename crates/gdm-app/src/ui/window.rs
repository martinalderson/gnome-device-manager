//! Main window: NavigationSplitView · sidebar | content stack.

use adw::prelude::*;

use super::pages::{build_for, Section};
use super::sidebar;

pub fn build(app: &adw::Application) -> adw::ApplicationWindow {
    let sidebar::SidebarBuild {
        widget: sidebar_widget,
        order,
    } = sidebar::build();

    let stack = adw::ViewStack::new();
    for section in &order {
        stack.add_named(&build_for(*section), Some(section.id()));
    }

    let refresh_button = gtk::Button::from_icon_name("view-refresh-symbolic");
    refresh_button.add_css_class("flat");
    refresh_button.set_tooltip_text(Some("Refresh current page"));

    let content_header = adw::HeaderBar::new();
    content_header.pack_end(&refresh_button);

    let content_toolbar = adw::ToolbarView::new();
    content_toolbar.add_top_bar(&content_header);
    content_toolbar.set_content(Some(&stack));

    let content_page = adw::NavigationPage::builder()
        .title(Section::Overview.title())
        .child(&content_toolbar)
        .build();

    let sidebar_header = adw::HeaderBar::new();
    let sidebar_toolbar = adw::ToolbarView::new();
    sidebar_toolbar.add_top_bar(&sidebar_header);
    sidebar_toolbar.set_content(Some(&sidebar_widget));

    let sidebar_page = adw::NavigationPage::builder()
        .title("Device Manager")
        .child(&sidebar_toolbar)
        .build();

    let split = adw::NavigationSplitView::builder()
        .min_sidebar_width(240.0)
        .max_sidebar_width(320.0)
        .sidebar_width_fraction(0.22)
        .sidebar(&sidebar_page)
        .content(&content_page)
        .build();

    {
        let stack = stack.clone();
        let order = order.clone();
        let content_page = content_page.clone();
        sidebar_widget.connect_selected_notify(move |s| {
            let idx = s.selected() as usize;
            if let Some(section) = order.get(idx) {
                stack.set_visible_child_name(section.id());
                content_page.set_title(section.title());
            }
        });
    }

    {
        let stack = stack.clone();
        refresh_button.connect_clicked(move |_| {
            let Some(name) = stack.visible_child_name() else {
                return;
            };
            let Some(section) = Section::ALL.iter().copied().find(|s| s.id() == name.as_str())
            else {
                return;
            };
            // ViewStack has no in-place "rebuild" — remove + re-add at the
            // same name and re-show.
            if let Some(old) = stack.child_by_name(&name) {
                stack.remove(&old);
            }
            stack.add_named(&build_for(section), Some(section.id()));
            stack.set_visible_child_name(section.id());
        });
    }

    sidebar_widget.set_selected(0);
    stack.set_visible_child_name(Section::Overview.id());

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("Device Manager")
        .default_width(1080)
        .default_height(720)
        .content(&split)
        .build();

    window
}
