use crate::StatsCC;
use crate::pagination::PageRequest;
use crate::request::{Request, Spec};
use crate::types::{ItemEntity, ItemsEntity, SearchItemsQuery};

/// Marketplace items. Need a key with the `items` scope
#[derive(Clone, Copy, Debug)]
pub struct Items<'a> {
    client: &'a StatsCC,
}

impl<'a> Items<'a> {
    pub(crate) fn new(client: &'a StatsCC) -> Self {
        Self { client }
    }

    /// `GET /v2/items`: a page of items by name, type and tag. Stream [`items`](PageRequest::items) to walk every
    /// page
    ///
    /// ```no_run
    /// # async fn run(statscc: statscc::StatsCC) -> statscc::Result<()> {
    /// use statscc::types::SearchItemsQuery;
    ///
    /// let query = SearchItemsQuery { tags: vec!["black-ice".into()], ..Default::default() };
    /// let items = statscc.items().search().params(query).to_vec(250).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn search(&self) -> PageRequest<ItemsEntity, SearchItemsQuery> {
        PageRequest::new(Request::new(self.client, Ok(Spec::get(["v2", "items"]))))
    }

    /// `GET /v2/items/{item_id}`: one item by Ubisoft's id for it
    pub fn get(&self, item_id: &str) -> Request<ItemEntity> {
        Request::new(self.client, Ok(Spec::get(["v2", "items", item_id])))
    }
}
