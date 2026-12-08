// SPDX-License-Identifier: MIT
#include <linux/module.h>

#include <tally/family.h>

static const u32 tally_tags[] = { 7, 8 };

static int tally_tag_step(void *ctx, u32 *out)
{
	size_t *i = ctx;

	if (*i == ARRAY_SIZE(tally_tags))
		return 0;

	*out = tally_tags[(*i)++];

	return 1;
}

static int tally_nl_get_doit(struct sk_buff *skb, struct genl_info *info)
{
	struct tally_nl_get_do_attrs x = { .id = 1, .name = "one" };

	return tally_nl_get_do_reply(info, &x);
}

static int tally_nl_get_dumpit(struct sk_buff *skb, struct netlink_callback *cb)
{
	struct tally_nl_changed_attrs changed = { .id = 1 };
	size_t i = 0;
	struct tally_nl_get_dump_attrs x = {
		.id = 1,
		.name = "one",
		.tag = { tally_tag_step, &i },
	};
	int err;

	if (cb->args[0])
		return 0;

	err = tally_nl_changed_event(skb, cb, &changed);

	if (!err)
		err = tally_nl_get_dump_reply(skb, cb, &x);

	if (err < 0)
		return err;

	cb->args[0] = 1;

	return skb->len;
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

static int tally_nl_walk_dumpit(struct sk_buff *skb, struct netlink_callback *cb)
{
	struct tally_nl_walk_attrs x = {
		.tag = { tally_tag_each, NULL },
		.peers = { tally_peer_each, NULL },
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

static int tally_nl_reset_doit(struct sk_buff *skb, struct genl_info *info)
{
	return 0;
}

static int __init tally_init(void)
{
	return genl_register_family(&tally_nl_family);
}

static void __exit tally_exit(void)
{
	genl_unregister_family(&tally_nl_family);
}

module_init(tally_init);
module_exit(tally_exit);

MODULE_LICENSE("Dual MIT/GPL");
MODULE_DESCRIPTION("Builds the generated family and reply headers of the tally spec");
