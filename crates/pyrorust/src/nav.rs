//! Pagination of inline keyboards (pyrofork `pyrogram.nav`, from
//! pyromod, D175).

use crate::helpers::{array_chunk, ButtonSpec};
use crate::ClientError;

type PageData = Box<dyn Fn(i64) -> String + Send + Sync>;
type ItemData<T> = Box<dyn Fn(&T, i64) -> String + Send + Sync>;

/// Pages of buttons for `objects` with a navigation row (pyrofork
/// `Pagination`).
pub struct Pagination<T> {
    objects: Vec<T>,
    page_data: PageData,
    item_data: ItemData<T>,
    item_title: ItemData<T>,
}

impl<T> std::fmt::Debug for Pagination<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Pagination")
            .field("objects", &self.objects.len())
            .finish_non_exhaustive()
    }
}

impl<T: std::fmt::Display + 'static> Pagination<T> {
    /// pyrofork's defaults: a page's data is its number, an item's data and
    /// title are `"[<page>] <item>"`.
    pub fn new(objects: Vec<T>) -> Pagination<T> {
        Pagination {
            objects,
            page_data: Box::new(|page| page.to_string()),
            item_data: Box::new(|item, page| format!("[{page}] {item}")),
            item_title: Box::new(|item, page| format!("[{page}] {item}")),
        }
    }
}

impl<T> Pagination<T> {
    /// Each page's callback data (pyrofork `page_data`).
    /// (Near the last page, pyrofork's arithmetic can give it 0 or a
    /// negative number.)
    pub fn page_data(mut self, f: impl Fn(i64) -> String + Send + Sync + 'static) -> Self {
        self.page_data = Box::new(f);
        self
    }

    /// Each item's callback data, with the page (pyrofork `item_data`).
    pub fn item_data(mut self, f: impl Fn(&T, i64) -> String + Send + Sync + 'static) -> Self {
        self.item_data = Box::new(f);
        self
    }

    /// Each item's text, with the page (pyrofork `item_title`).
    pub fn item_title(mut self, f: impl Fn(&T, i64) -> String + Send + Sync + 'static) -> Self {
        self.item_title = Box::new(f);
        self
    }

    /// The rows of the page (pyrofork `Pagination.create`): its items,
    /// `columns` per row and `lines * columns` per page, then the
    /// navigation row when there is more than one page, for
    /// [`crate::helpers::ikb`]. A page of 0 or less is the first. `lines`
    /// or `columns` of 0 is `InvalidArgument` (pyrofork: ZeroDivisionError).
    pub fn create(
        &self,
        page: i64,
        lines: usize,
        columns: usize,
    ) -> Result<Vec<Vec<ButtonSpec>>, ClientError> {
        let per_page = lines * columns;
        if per_page == 0 {
            return Err(ClientError::InvalidArgument(
                "a page needs at least one line and one column",
            ));
        }
        let page = page.max(1);
        let total = self.objects.len();
        let offset = usize::try_from(page - 1)
            .unwrap_or(usize::MAX)
            .saturating_mul(per_page)
            .min(total);
        let stop = offset.saturating_add(per_page).min(total);
        let last_page = i64::try_from(total.div_ceil(per_page)).unwrap_or(i64::MAX);

        let button = |text: String, data: String| ButtonSpec::from((text, data));
        let data = |n: i64| (self.page_data)(n);
        let current = |n: i64| {
            if n == page {
                format!("· {n} ·")
            } else {
                n.to_string()
            }
        };
        let mut nav = Vec::new();
        if page <= 3 {
            for n in (1..=3).filter(|&n| n <= last_page) {
                nav.push(button(current(n), data(n)));
            }
            if last_page >= 4 {
                let text = if last_page > 5 { "4 ›" } else { "4" };
                nav.push(button(text.into(), data(4)));
            }
            if last_page > 4 {
                let text = if last_page > 5 {
                    format!("{last_page} »")
                } else {
                    last_page.to_string()
                };
                nav.push(button(text, data(last_page)));
            }
        } else if page >= last_page - 2 {
            let far = last_page - 4 > 1;
            let first = if far { "« 1" } else { "1" };
            nav.push(button(first.into(), data(1)));
            let back = last_page - 3;
            let text = if far {
                format!("‹ {back}")
            } else {
                back.to_string()
            };
            nav.push(button(text, data(back)));
            for n in last_page - 2..=last_page {
                nav.push(button(current(n), data(n)));
            }
        } else {
            nav = vec![
                button("« 1".into(), data(1)),
                button(format!("‹ {}", page - 1), data(page - 1)),
                button(format!("· {page} ·"), "noop".into()),
                button(format!("{} ›", page + 1), data(page + 1)),
                button(format!("{last_page} »"), data(last_page)),
            ];
        }

        let buttons: Vec<ButtonSpec> = self.objects[offset..stop]
            .iter()
            .map(|item| button((self.item_title)(item, page), (self.item_data)(item, page)))
            .collect();
        let mut rows = array_chunk(&buttons, columns);
        if last_page > 1 {
            rows.push(nav);
        }
        Ok(rows)
    }
}
