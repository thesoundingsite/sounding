// The page's entry: the four walks, by view and tier.

import { mountWalk } from "./page.js";
import { hostedWalk, freeWalk } from "./scenes.js";
import { simpleWalk } from "./simple-scenes.js";

mountWalk({
  overview: { hosted: () => simpleWalk("hosted"), free: () => simpleWalk("free") },
  detailed: { hosted: hostedWalk, free: freeWalk },
});
