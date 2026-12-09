/* SPDX-License-Identifier: MIT */
#pragma once

#include <stdio.h>

#include "stock_nl_family.h"

static const char *variant = "";

static bool is(const char *x)
{
	return strcmp(variant, x) == 0;
}

struct u32s {
	const u32 *v;
	size_t n, i;
};

static int u32_step(void *ctx, u32 *out)
{
	struct u32s *x = ctx;

	if (x->i == x->n)
		return 0;

	*out = x->v[x->i++];

	return 1;
}

static int stock_nl_widths_dumpit(struct sk_buff *skb, struct netlink_callback *cb)
{
	struct stock_nl_widths_attrs x = {
		.small = 0x12,
		.half = 0x3456,
		.id = 0x789abcde,
		.size = 0x0102030405060708ull,
		.delta = -2,
		.shift = -300,
		.offset = -70000,
		.balance = -5000000000ll,
	};

	return stock_nl_widths_dump_reply(skb, cb, &x);
}

static int stock_nl_varied_dumpit(struct sk_buff *skb, struct netlink_callback *cb)
{
	struct stock_nl_varied_attrs x = { .count = 7, .change = -7 };

	if (is("large")) {
		x.count = 1ull << 40;
		x.change = -(1ll << 40);
	}

	return stock_nl_varied_dump_reply(skb, cb, &x);
}

static int stock_nl_states_dumpit(struct sk_buff *skb, struct netlink_callback *cb)
{
	struct stock_nl_states_attrs x = { .state = STOCK_STATE_GONE };

	return stock_nl_states_dump_reply(skb, cb, &x);
}

static int stock_nl_flags_dumpit(struct sk_buff *skb, struct netlink_callback *cb)
{
	struct stock_nl_flags_attrs x = { .id = 3, .live = is("on") };

	return stock_nl_flags_dump_reply(skb, cb, &x);
}

static int stock_nl_texts_dumpit(struct sk_buff *skb, struct netlink_callback *cb)
{
	struct stock_nl_texts_attrs x = {
		.name = is("null") ? NULL : "hello",
		.blob = { .data = "\x01\x02\x03", .len = 3 },
	};

	return stock_nl_texts_dump_reply(skb, cb, &x);
}

static int stock_nl_orders_dumpit(struct sk_buff *skb, struct netlink_callback *cb)
{
	struct stock_nl_orders_attrs x = { .port = 0x1234, .addr = 0x0a000001 };

	return stock_nl_orders_dump_reply(skb, cb, &x);
}

static int stock_nl_owners_dumpit(struct sk_buff *skb, struct netlink_callback *cb)
{
	struct stock_nl_owner owner = { .uid = 1000, .alias = is("bare") ? NULL : "root" };
	struct stock_nl_owners_attrs x = { .id = 5, .owner = is("null") ? NULL : &owner };

	return stock_nl_owners_dump_reply(skb, cb, &x);
}

static int stock_nl_optionals_dumpit(struct sk_buff *skb, struct netlink_callback *cb)
{
	struct stock_nl_owner parent = { .uid = 1 };
	struct stock_nl_optionals_attrs x = { 0 };

	if (is("all")) {
		x.present.weight = 1;
		x.weight = 5;
		x.note = "n";
		x.extra.data = "\xff";
		x.extra.len = 1;
		x.parent = &parent;
	}

	return stock_nl_optionals_dump_reply(skb, cb, &x);
}

static int stock_nl_routes_dumpit(struct sk_buff *skb, struct netlink_callback *cb)
{
	struct stock_nl_wire wire = { .port = 80 };
	struct stock_nl_route route = { .kind = STOCK_NL_ROUTE_WIRE, .wire = &wire };
	struct stock_nl_routes_attrs x = { .route = &route };

	if (is("hops")) {
		route.kind = STOCK_NL_ROUTE_HOPS;
		route.hops = 3;
	}

	if (is("null"))
		route.wire = NULL;

	if (is("zero"))
		route.kind = 0;

	return stock_nl_routes_dump_reply(skb, cb, &x);
}

static const u32 get_tag[] = { 5, 6 };

static int stock_nl_get_doit(struct sk_buff *skb, struct genl_info *info)
{
	struct u32s tags = { get_tag, 2, 0 };
	struct stock_nl_get_attrs x = { .id = 4, .name = "four", .tag = { u32_step, &tags } };

	(void)skb;

	return stock_nl_get_do_reply(info, &x);
}

static int stock_nl_get_dumpit(struct sk_buff *skb, struct netlink_callback *cb)
{
	struct u32s tags = { get_tag, 2, 0 };
	struct stock_nl_get_attrs x = { .id = 4, .name = "four", .tag = { u32_step, &tags } };

	return stock_nl_get_dump_reply(skb, cb, &x);
}

struct counter {
	const char *name;
	u8 unit;
	u64 count;
	u32 limit;
	const u8 *mark;
	u16 len;
};

static const u8 counter_marks[] = { 0xaa, 0xbb, 0xcc };

static struct counter counter_table[] = {
	{ "rx", 1, 10, 100, counter_marks, 1 },
	{ "tx", 2, 1ull << 40, 200, counter_marks + 1, 2 },
	{ "drop", 3, 0, 300, counter_marks, 0 },
};

struct counters {
	const struct counter *v;
	size_t n, i, fail;
	bool has_limit;
};

static struct counters counters_case(void)
{
	struct counters x = { counter_table, ARRAY_SIZE(counter_table), 0, (size_t)-1, true };

	if (is("empty"))
		x.n = 0;

	if (is("absent"))
		x.has_limit = false;

	if (is("fail"))
		x.fail = 1;

	if (is("null"))
		counter_table[1].name = NULL;

	return x;
}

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

struct dump_case {
	const char *name;
	int (*run)(struct sk_buff *skb, struct netlink_callback *cb);
};

static const char *error(int err)
{
	static char text[16];

	switch (-err) {
	case 0:
		return "0";
	case EMSGSIZE:
		return "EMSGSIZE";
	case EINVAL:
		return "EINVAL";
	case EIO:
		return "EIO";
	case ENOMEM:
		return "ENOMEM";
	}

	snprintf(text, sizeof(text), "%d", err);

	return text;
}

static void show(int err, const struct sk_buff *skb)
{
	unsigned int i;

	printf("result: %s\n", error(err));

	for (i = 0; skb && i < skb->len; i++)
		printf("%02x", skb->data[i]);

	printf("\n");
}

static int parse(int argc, char **argv, char *name, size_t size, size_t *limit)
{
	char *colon;

	if (argc != 4 || strlen(argv[1]) >= size)
		return -1;

	strcpy(name, argv[1]);
	colon = strchr(name, ':');

	if (colon) {
		*colon = '\0';
		variant = colon + 1;
	}

	*limit = strtoul(argv[2], NULL, 10);
	standin_strict_alignment = atoi(argv[3]);
	stock_nl_family.id = 32;

	return 0;
}

static int dump(const struct dump_case *cases, size_t n, const char *name, size_t limit)
{
	struct sk_buff request = { .cb = { .portid = 77 } };
	struct nlmsghdr nlh = { .nlmsg_seq = 9 };
	struct netlink_callback cb = { .skb = &request, .nlh = &nlh };
	size_t i;

	for (i = 0; i < n; i++) {
		struct sk_buff *skb;
		int err;

		if (strcmp(cases[i].name, name) != 0)
			continue;

		skb = standin_skb(limit);

		if (!skb)
			return 3;

		err = stock_nl_begin_event(skb, &cb);

		if (!err)
			err = cases[i].run(skb, &cb);

		show(err, skb);
		nlmsg_free(skb);

		return 0;
	}

	return 2;
}
