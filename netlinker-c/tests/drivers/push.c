/* SPDX-License-Identifier: MIT */
#include "stock.h"
#include "step.h"

struct tags {
	const u32 *v;
	size_t n;
};

static int tag_each(void *ctx, int (*put)(void *to, const u32 *item), void *to)
{
	const struct tags *x = ctx;
	size_t i;
	int err;

	for (i = 0; i < x->n; i++) {
		err = put(to, &x->v[i]);

		if (err < 0)
			return err;
	}

	return 0;
}

struct labels {
	const char *const *v;
	size_t n, fail;
};

static int label_each(void *ctx, int (*put)(void *to, const char *const *item), void *to)
{
	const struct labels *x = ctx;
	size_t i;
	int err;

	for (i = 0; i < x->n; i++) {
		if (i == x->fail)
			return -EIO;

		err = put(to, &x->v[i]);

		if (err < 0)
			return err;
	}

	return 0;
}

struct bins {
	const u32 *ids;
	size_t n;
};

static int bin_each(void *ctx, int (*put)(void *to, const struct stock_nl_bin *item), void *to)
{
	const struct bins *x = ctx;
	size_t i;
	int err;

	for (i = 0; i < x->n; i++) {
		struct stock_nl_bin item = { .id = x->ids[i] };

		err = put(to, &item);

		if (err < 0)
			return err;
	}

	return 0;
}

struct shelf {
	u16 row;
	struct u32s slots;
	struct bins bins;
};

struct shelves {
	struct shelf *v;
	size_t n;
};

static int shelf_each(void *ctx, int (*put)(void *to, const struct stock_nl_shelf *item), void *to)
{
	const struct shelves *x = ctx;
	size_t i;
	int err;

	for (i = 0; i < x->n; i++) {
		struct shelf *s = &x->v[i];
		struct stock_nl_shelf item = {
			.row = s->row,
			.slot = { u32_step, &s->slots },
			.bin = { bin_each, &s->bins },
		};

		err = put(to, &item);

		if (err < 0)
			return err;
	}

	return 0;
}

static int stock_nl_lists_dumpit(struct sk_buff *skb, struct netlink_callback *cb)
{
	static const u32 tag[] = { 1, 2, 3 };
	static const char *const label[] = { "a", "bc" };
	static const u32 slot[] = { 7 };
	static const u32 bin[] = { 9, 10 };
	struct shelf shelf[] = {
		{ .row = 1, .slots = { slot, 1, 0 }, .bins = { bin, 2 } },
		{ .row = 2 },
	};
	struct tags tags = { tag, 3 };
	struct labels labels = { label, 2, (size_t)-1 };
	struct shelves shelves = { shelf, 2 };
	struct stock_nl_lists_attrs x = {
		.tag = { tag_each, &tags },
		.label = { label_each, &labels },
		.shelf = { shelf_each, &shelves },
	};

	if (is("empty")) {
		tags.n = 0;
		labels.n = 0;
		shelves.n = 0;
	}

	if (is("null"))
		x.tag.each = NULL;

	if (is("fail"))
		labels.fail = 1;

	return stock_nl_lists_dump_reply(skb, cb, &x);
}

static int counter_each(void *ctx, int (*put)(void *to, const struct stock_nl_counter *item), void *to)
{
	struct stock_nl_counter item;
	int err;

	while ((err = counter_step(ctx, &item)) > 0) {
		err = put(to, &item);

		if (err < 0)
			return err;
	}

	return err;
}

static int stock_nl_counters_dumpit(struct sk_buff *skb, struct netlink_callback *cb)
{
	struct counters counters = counters_case();
	struct stock_nl_counters_attrs x = { .counter = { counter_each, &counters } };

	return stock_nl_counters_dump_reply(skb, cb, &x);
}

static const struct dump_case cases[] = {
	{ "lists", stock_nl_lists_dumpit },
	{ "counters", stock_nl_counters_dumpit },
};

int main(int argc, char **argv)
{
	char name[32];
	size_t limit;

	if (parse(argc, argv, name, sizeof(name), &limit))
		return 2;

	return dump(cases, ARRAY_SIZE(cases), name, limit);
}
