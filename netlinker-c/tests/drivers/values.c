/* SPDX-License-Identifier: MIT */
#include "stock.h"

static __always_inline int stock_nl_counters_attrs_counter_each(void *ctx, struct sk_buff *msg, int type)
{
	const struct counters *x = ctx;
	size_t i;
	int err;

	for (i = 0; i < x->n; i++) {
		const struct counter *c = &x->v[i];

		if (i == x->fail)
			return -EIO;

		err = stock_nl_counter_nest_values(msg, type, c->name, c->unit, c->count, x->has_limit, c->limit, c->mark, c->len);

		if (err < 0)
			return err;
	}

	return 0;
}

static int stock_nl_lists_dumpit(struct sk_buff *skb, struct netlink_callback *cb)
{
	(void)skb;
	(void)cb;

	return 0;
}

static int stock_nl_counters_dumpit(struct sk_buff *skb, struct netlink_callback *cb)
{
	struct counters counters = counters_case();
	struct stock_nl_counters_attrs x = { .counter = { &counters } };

	return stock_nl_counters_dump_reply(skb, cb, &x);
}

static int items(struct sk_buff *skb, struct netlink_callback *cb)
{
	struct counters counters = counters_case();

	(void)cb;

	return stock_nl_counters_attrs_counter_each(&counters, skb, STOCK_A_ITEM_COUNTER);
}

static const struct dump_case cases[] = {
	{ "counters", stock_nl_counters_dumpit },
	{ "items", items },
};

int main(int argc, char **argv)
{
	char name[32];
	size_t limit;

	if (parse(argc, argv, name, sizeof(name), &limit))
		return 2;

	return dump(cases, ARRAY_SIZE(cases), name, limit);
}
