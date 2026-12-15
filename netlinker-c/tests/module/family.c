// SPDX-License-Identifier: MIT
#include <linux/module.h>
#include <net/genetlink.h>

static int tally_filter(struct netlink_callback *cb);

#include <tally/family.h>

#include "register.h"

#define TALLY_COUNT 2000

struct tally_list {
	const u32 *tags;
	size_t len;
	size_t i;
};

struct tally {
	struct tally_nl_get_attrs x;
	struct tally_list tags;
};

static const u32 tally_tags[] = { 7, 8, 9 };

static const struct tally_nl_peer tally_peers[] = {
	{ .addr = 0x0a000001 },
	{ .addr = 0x0a000002 },
	{ .addr = 0x0a000003 },
	{ .addr = 0x0a000009 },
};

static const struct tally_nl_via tally_by_peer = { .kind = TALLY_NL_VIA_PEER, .peer = &tally_peers[3] };

static const struct tally_nl_via tally_by_port = { .kind = TALLY_NL_VIA_PORT, .port = 8080 };

static const struct tally tallies[] = {
	{
		.x = {
			.present = { .limit = 1 },
			.id = 1,
			.name = "one",
			.mode = TALLY_MODE_IDLE,
			.limit = 200000,
			.note = "first",
			.peer = &tally_peers[0],
			.via = &tally_by_peer,
		},
		.tags = { .tags = tally_tags, .len = 2 },
	},
	{
		.x = {
			.id = 2,
			.name = "two",
			.mode = TALLY_MODE_BUSY,
			.peer = &tally_peers[1],
			.via = &tally_by_port,
		},
	},
	{
		.x = {
			.present = { .limit = 1 },
			.id = 3,
			.name = "three",
			.mode = TALLY_MODE_BUSY,
			.limit = 300000,
			.peer = &tally_peers[2],
			.via = &tally_by_port,
		},
		.tags = { .tags = &tally_tags[2], .len = 1 },
	},
};

static int tally_tag_step(void *ctx, u32 *out)
{
	struct tally_list *x = ctx;

	if (x->i == x->len)
		return 0;

	*out = x->tags[x->i++];

	return 1;
}

static void tally_fill(const struct tally *e, struct tally_list *tags, struct tally_nl_get_attrs *x)
{
	*tags = e->tags;
	*x = e->x;
	x->tag.next = tally_tag_step;
	x->tag.ctx = tags;
}

static const struct tally *tally_find(u32 id)
{
	size_t i;

	for (i = 0; i < ARRAY_SIZE(tallies); i++)
		if (tallies[i].x.id == id)
			return &tallies[i];

	return NULL;
}

static int tally_nl_get_doit(struct sk_buff *skb, struct genl_info *info)
{
	struct tally_nl_get_do_req req;
	const struct tally *e;
	struct tally_list tags;
	struct tally_nl_get_attrs x;
	int err;

	err = tally_nl_get_do_req_parse(info->nlhdr, &req, info->extack);

	if (err)
		return err;

	if (!req.present.id) {
		NL_SET_ERR_MSG(info->extack, "the request has no tally id");

		return -EINVAL;
	}

	e = tally_find(req.id);

	if (!e) {
		NL_SET_ERR_MSG(info->extack, "no tally has this id");

		return -ENOENT;
	}

	tally_fill(e, &tags, &x);

	return tally_nl_get_do_reply(info, &x);
}

static struct tally_nl_cursor *tally_dump_tags(struct netlink_callback *cb)
{
	BUILD_BUG_ON(sizeof(struct tally_nl_cursor) > sizeof(cb->args) - 3 * sizeof(cb->args[0]));

	return (struct tally_nl_cursor *)&cb->args[3];
}

static int tally_filter(struct netlink_callback *cb)
{
	struct tally_nl_get_dump_req req;
	int err;

	err = tally_nl_get_dump_req_parse(cb->nlh, &req, cb->extack);

	if (err)
		return err;

	cb->args[1] = req.mode;
	cb->args[2] = req.present.tag;
	*tally_dump_tags(cb) = req.tag;

	return 0;
}

static int tally_tag_dumpit(struct sk_buff *skb, struct netlink_callback *cb)
{
	struct tally_nl_cursor *tags = tally_dump_tags(cb);
	struct tally_nl_cursor next = *tags;
	struct tally one = tallies[0];
	struct tally_list list;
	struct tally_nl_get_attrs x;
	u32 tag;
	int err;

	while (tally_nl_get_dump_req_tag_next(&next, &tag)) {
		one.tags = (struct tally_list){ .tags = &tag, .len = 1 };

		tally_fill(&one, &list, &x);

		err = tally_nl_get_dump_reply(skb, cb, &x);

		if (err == -EMSGSIZE && skb->len)
			break;

		if (err < 0)
			return err;

		*tags = next;
	}

	return skb->len;
}

static int tally_nl_get_dumpit(struct sk_buff *skb, struct netlink_callback *cb)
{
	struct tally_nl_changed_attrs changed = { .id = 1 };
	struct tally_list tags;
	struct tally_nl_get_attrs x;
	size_t i;
	int err;

	if (cb->args[2])
		return tally_tag_dumpit(skb, cb);

	if (cb->args[0])
		return 0;

	err = tally_nl_changed_event(skb, cb, &changed);

	for (i = 0; !err && i < ARRAY_SIZE(tallies); i++) {
		if (cb->args[1] && tallies[i].x.mode != cb->args[1])
			continue;

		tally_fill(&tallies[i], &tags, &x);

		err = tally_nl_get_dump_reply(skb, cb, &x);
	}

	if (err < 0)
		return err;

	cb->args[0] = 1;

	return skb->len;
}

static int tally_nl_reset_doit(struct sk_buff *skb, struct genl_info *info)
{
	return 0;
}

struct tally_entry {
	u32 tag;
	u32 addr;
};

static const struct tally_entry tally_table[] = { { 7, 0x0a000001 }, { 8, 0x0a000002 } };

static int tally_for_each(int (*fn)(const struct tally_entry *e, void *arg), void *arg)
{
	size_t i;
	int err;

	for (i = 0; i < ARRAY_SIZE(tally_table); i++) {
		err = fn(&tally_table[i], arg);

		if (err)
			return err;
	}

	return 0;
}

struct tally_tag_to {
	int (*put)(void *to, const u32 *item);
	void *to;
};

static int tally_tag_one(const struct tally_entry *e, void *arg)
{
	struct tally_tag_to *x = arg;

	return x->put(x->to, &e->tag);
}

static int tally_tag_each(void *ctx, int (*put)(void *to, const u32 *item), void *to)
{
	struct tally_tag_to x = { put, to };

	return tally_for_each(tally_tag_one, &x);
}

struct tally_peer_to {
	int (*put)(void *to, const struct tally_nl_peer *item);
	void *to;
};

static int tally_peer_one(const struct tally_entry *e, void *arg)
{
	struct tally_peer_to *x = arg;
	struct tally_nl_peer item = { .addr = e->addr };

	return x->put(x->to, &item);
}

static int tally_peer_each(void *ctx, int (*put)(void *to, const struct tally_nl_peer *item), void *to)
{
	struct tally_peer_to x = { put, to };

	return tally_for_each(tally_peer_one, &x);
}

static __always_inline int tally_nl_walk_attrs_hosts_each(void *ctx, struct sk_buff *msg, int type)
{
	size_t i;
	int err;

	for (i = 0; i < ARRAY_SIZE(tally_table); i++) {
		err = tally_nl_peer_nest_values(msg, type, tally_table[i].addr);

		if (err < 0)
			return err;
	}

	return 0;
}

static int tally_nl_walk_dumpit(struct sk_buff *skb, struct netlink_callback *cb)
{
	struct tally_nl_walk_attrs x = {
		.tag = { tally_tag_each, NULL },
		.peers = { tally_peer_each, NULL },
		.hosts = { NULL },
	};
	int err;

	if (cb->args[0])
		return 0;

	err = tally_nl_walk_dump_reply(skb, cb, &x);

	if (err < 0)
		return err;

	cb->args[0] = 1;

	return skb->len;
}

static int tally_nl_sample_doit(struct sk_buff *skb, struct genl_info *info)
{
	static const u8 blob[] = { 1, 2, 3 };
	struct tally_nl_sample_attrs x = {
		.small = 200,
		.half = 60000,
		.word = 4000000000U,
		.size = 1ULL << 40,
		.delta = -8,
		.shift = -16000,
		.offset = -2000000000,
		.balance = -(1LL << 40),
		.count = 1ULL << 33,
		.change = -9,
		.live = true,
		.port = 8080,
		.addr = 0xc0a80102,
		.label = "every kind",
		.blob = { blob, sizeof(blob) },
	};

	return tally_nl_sample_do_reply(info, &x);
}

static int tally_nl_count_dumpit(struct sk_buff *skb, struct netlink_callback *cb)
{
	struct tally_nl_count_attrs x;
	int err;

	for (; cb->args[0] < TALLY_COUNT; cb->args[0]++) {
		x.id = cb->args[0] + 1;

		err = tally_nl_count_dump_reply(skb, cb, &x);

		if (err == -EMSGSIZE && skb->len)
			break;

		if (err < 0)
			return err;
	}

	return skb->len;
}

static int __init tally_init(void)
{
	int err = genl_register_family(&tally_nl_family);

	if (err)
		return err;

	err = hush_register();

	if (err)
		genl_unregister_family(&tally_nl_family);

	return err;
}

static void __exit tally_exit(void)
{
	hush_unregister();
	genl_unregister_family(&tally_nl_family);
}

module_init(tally_init);
module_exit(tally_exit);

MODULE_LICENSE("Dual MIT/GPL");
MODULE_DESCRIPTION("Serves the tally and hush families through the generated headers, for the live tests");
