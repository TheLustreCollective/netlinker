/* SPDX-License-Identifier: MIT */
#include "stock_nl_reply.h"

struct counter {
	const char *name;
	u8 unit;
	u64 count;
	u32 limit;
	const u8 *mark;
	u16 len;
};

struct counters {
	const struct counter *v;
	size_t n;
};

static __always_inline int stock_nl_counters_attrs_counter_each(void *ctx, struct sk_buff *msg, int type)
{
	const struct counters *x = ctx;
	size_t i;
	int err;

	for (i = 0; i < x->n; i++) {
		const struct counter *c = &x->v[i];

		err = stock_nl_counter_nest_values(msg, type, c->name, c->unit, c->count, true, c->limit, c->mark, c->len);

		if (err < 0)
			return err;
	}

	return 0;
}

int counters_put(struct sk_buff *msg, struct counters *counters);

int counters_put(struct sk_buff *msg, struct counters *counters)
{
	struct stock_nl_counters_attrs x = { .counter = { counters } };

	return stock_nl_counters_attrs_put(msg, &x);
}
