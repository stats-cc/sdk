use crate::StatsCC;
use crate::request::{ConfigParams, Request, Spec};
use crate::types::{ConfigEntity, ConfigObjectsEntity};

/// Game concepts every other response refers to by slug: seasons, ranks, operators, maps, modes, platforms. Needs no
/// key and never counts against the quota.
#[derive(Clone, Copy, Debug)]
pub struct Config<'a> {
	client: &'a StatsCC,
}

impl<'a> Config<'a> {
	pub(crate) fn new(client: &'a StatsCC) -> Self {
		Self { client }
	}

	/// `GET /v2/config`: every slug other responses use, with display strings. Never rate limited or counted.
	///
	/// ```no_run
	/// # async fn run(statscc: statscc::StatsCC) -> statscc::Result<()> {
	/// use statscc::ConfigParams;
	///
	/// let config = statscc.config().get().params(ConfigParams::locale("fr")).await?;
	/// # Ok(())
	/// # }
	/// ```
	pub fn get(&self) -> Request<ConfigEntity, ConfigParams> {
		Request::new(self.client, Ok(Spec::get(["v2", "config"])))
	}

	/// `GET /v2/config/objects`: the config's object lists, such as operators, weapons and gadgets.
	pub fn objects(&self) -> Request<ConfigObjectsEntity, ConfigParams> {
		Request::new(self.client, Ok(Spec::get(["v2", "config", "objects"])))
	}
}
