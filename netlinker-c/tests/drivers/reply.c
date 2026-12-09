/* SPDX-License-Identifier: MIT */
#include "stock.h"
#include "step.h"

struct texts {
	const char *const *v;
	size_t n, i, fail;
};

static int text_step(void *ctx, const char **out)
{
	struct texts *x = ctx;

	if (x->i == x->fail)
		return -EIO;

	if (x->i == x->n)
		return 0;

	*out = x->v[x->i++];

	return 1;
}

struct bins {
	const u32 *ids;
	size_t n, i;
};

static int bin_step(void *ctx, struct stock_nl_bin *out)
{
	struct bins *x = ctx;

	if (x->i == x->n)
		return 0;

	out->id = x->ids[x->i++];

	return 1;
}

struct shelf {
	u16 row;
	struct u32s slots;
	struct bins bins;
};

struct shelves {
	struct shelf *v;
	size_t n, i;
};

static int shelf_step(void *ctx, struct stock_nl_shelf *out)
{
	struct shelves *x = ctx;
	struct shelf *s;

	if (x->i == x->n)
		return 0;

	s = &x->v[x->i++];
	out->row = s->row;
	out->slot.next = u32_step;
	out->slot.ctx = &s->slots;
	out->bin.next = bin_step;
	out->bin.ctx = &s->bins;

	return 1;
}

static int stock_nl_lists_dumpit(struct sk_buff *skb, struct netlink_callback *cb)
{
	static const u32 tag[] = { 1, 2, 3 };
	static const char *const label[] = { "a", "bc" };
	static const u32 slot[] = { 7 };
	static const u32 bin[] = { 9, 10 };
	struct shelf shelf[] = {
		{ .row = 1, .slots = { slot, 1, 0 }, .bins = { bin, 2, 0 } },
		{ .row = 2 },
	};
	struct u32s tags = { tag, 3, 0 };
	struct texts labels = { label, 2, 0, (size_t)-1 };
	struct shelves shelves = { shelf, 2, 0 };
	struct stock_nl_lists_attrs x = {
		.tag = { u32_step, &tags },
		.label = { text_step, &labels },
		.shelf = { shelf_step, &shelves },
	};

	if (is("empty")) {
		tags.n = 0;
		labels.n = 0;
		shelves.n = 0;
	}

	if (is("null"))
		x.tag.next = NULL;

	if (is("fail"))
		labels.fail = 1;

	return stock_nl_lists_dump_reply(skb, cb, &x);
}

static int stock_nl_counters_dumpit(struct sk_buff *skb, struct netlink_callback *cb)
{
	struct counters counters = counters_case();
	struct stock_nl_counters_attrs x = { .counter = { counter_step, &counters } };

	return stock_nl_counters_dump_reply(skb, cb, &x);
}

static int notice(struct sk_buff *skb, struct netlink_callback *cb)
{
	struct stock_nl_notice_attrs x = { .id = 12 };

	return stock_nl_notice_event(skb, cb, &x);
}

static int nest(struct sk_buff *skb, struct netlink_callback *cb)
{
	struct stock_nl_owner owner = { .uid = 1000, .alias = "root" };

	(void)cb;

	return stock_nl_owner_nest(skb, STOCK_A_ITEM_OWNER, &owner);
}

static int nothing(struct sk_buff *skb, struct netlink_callback *cb)
{
	(void)skb;
	(void)cb;

	return 0;
}

static const struct dump_case cases[] = {
	{ "begin", nothing },
	{ "notice", notice },
	{ "nest", nest },
	{ "widths", stock_nl_widths_dumpit },
	{ "varied", stock_nl_varied_dumpit },
	{ "states", stock_nl_states_dumpit },
	{ "flags", stock_nl_flags_dumpit },
	{ "texts", stock_nl_texts_dumpit },
	{ "orders", stock_nl_orders_dumpit },
	{ "owners", stock_nl_owners_dumpit },
	{ "optionals", stock_nl_optionals_dumpit },
	{ "routes", stock_nl_routes_dumpit },
	{ "lists", stock_nl_lists_dumpit },
	{ "get", stock_nl_get_dumpit },
	{ "counters", stock_nl_counters_dumpit },
};

int main(int argc, char **argv)
{
	struct genl_info info = { .snd_portid = 77, .snd_seq = 9 };
	char name[32];
	size_t limit;

	if (parse(argc, argv, name, sizeof(name), &limit))
		return 2;

	if (strcmp(name, "get-do") == 0) {
		int err;

		standin_default_size = limit;
		err = stock_nl_get_doit(NULL, &info);
		show(err, info.sent);

		if (info.sent)
			nlmsg_free(info.sent);

		return 0;
	}

	return dump(cases, ARRAY_SIZE(cases), name, limit);
}
