/* SPDX-License-Identifier: MIT */
#pragma once

#include "stock.h"

static inline int counter_step(void *ctx, struct stock_nl_counter *out)
{
	struct counters *x = ctx;
	const struct counter *c;

	if (x->i == x->fail)
		return -EIO;

	if (x->i == x->n)
		return 0;

	c = &x->v[x->i++];
	out->present.limit = x->has_limit;
	out->name = c->name;
	out->unit = c->unit;
	out->count = c->count;
	out->limit = c->limit;
	out->mark.data = c->mark;
	out->mark.len = c->len;

	return 1;
}
