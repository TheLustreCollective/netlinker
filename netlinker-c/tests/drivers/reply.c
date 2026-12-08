/* SPDX-License-Identifier: MIT */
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

static const struct {
	const char *name;
	int (*run)(struct sk_buff *skb, struct netlink_callback *cb);
} cases[] = {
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

int main(int argc, char **argv)
{
	struct sk_buff request = { .cb = { .portid = 77 } };
	struct nlmsghdr nlh = { .nlmsg_seq = 9 };
	struct netlink_callback cb = { .skb = &request, .nlh = &nlh };
	struct genl_info info = { .snd_portid = 77, .snd_seq = 9 };
	char name[32];
	char *colon;
	size_t limit;
	size_t i;

	if (argc != 4 || strlen(argv[1]) >= sizeof(name))
		return 2;

	strcpy(name, argv[1]);
	colon = strchr(name, ':');

	if (colon) {
		*colon = '\0';
		variant = colon + 1;
	}

	limit = strtoul(argv[2], NULL, 10);
	standin_strict_alignment = atoi(argv[3]);
	stock_nl_family.id = 32;

	if (strcmp(name, "get-do") == 0) {
		int err;

		standin_default_size = limit;
		err = stock_nl_get_doit(NULL, &info);
		show(err, info.sent);

		if (info.sent)
			nlmsg_free(info.sent);

		return 0;
	}

	for (i = 0; i < ARRAY_SIZE(cases); i++) {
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
