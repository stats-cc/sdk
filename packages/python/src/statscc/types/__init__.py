"""Every model the client returns and every parameter set it takes.

`siege` and `params` are generated from openapi/siege.json. `webhooks` holds the webhook event bodies, written by hand
because the document describes the API's routes, not the requests stats.cc sends. `ids` names the prefixed ids.
"""

from .ids import *  # noqa: F403
from .params import *  # noqa: F403
from .siege import *  # noqa: F403
from .webhooks import *  # noqa: F403
