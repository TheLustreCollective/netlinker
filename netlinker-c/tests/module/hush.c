// SPDX-License-Identifier: MIT
#include <linux/module.h>
#include <linux/slab.h>
#include <net/genetlink.h>

#include <hush/family.h>

#include "register.h"

#define HUSH_FAILS 9
#define HUSH_LIST 3000

static u16 hush_marked;

static const struct hush_nl_peer hush_peers[] = { { .addr = 0x0a000001 }, { .addr = 0x0a000002 } };

/* The genl_ops table has no policy, so info->attrs is NULL: parse here. */
static int hush_parse(struct genl_info *info, const struct nla_policy *policy, struct nlattr **tb)
{
	int err = nlmsg_parse(info->nlhdr, GENL_HDRLEN, tb, HUSH_A_MAX, policy, info->extack);

	if (err)
		return err;

	if (!tb[HUSH_A_ID]) {
		NL_SET_ERR_MSG(info->extack, "the request has no id");

		return -EINVAL;
	}

	return 0;
}

static int hush_nl_echo_doit(struct sk_buff *skb, struct genl_info *info)
{
	struct nlattr *tb[HUSH_A_MAX + 1];
	struct hush_nl_echo_attrs x = {
		.flags = info->nlhdr->nlmsg_flags,
		.marked = READ_ONCE(hush_marked),
	};
	int err = hush_parse(info, hush_echo_nl_policy, tb);

	if (err)
		return err;

	x.id = nla_get_u32(tb[HUSH_A_ID]);

	return hush_nl_echo_do_reply(info, &x);
}

/* The bug that the test needs: success with no reply. */
static int hush_nl_mute_doit(struct sk_buff *skb, struct genl_info *info)
{
	return 0;
}

static int hush_nl_mark_doit(struct sk_buff *skb, struct genl_info *info)
{
	WRITE_ONCE(hush_marked, info->nlhdr->nlmsg_flags);

	return 0;
}

struct hush_tags {
	u32 tags[2];
	size_t i;
};

static int hush_tag_next(void *ctx, u32 *out)
{
	struct hush_tags *x = ctx;

	if (x->i == ARRAY_SIZE(x->tags))
		return 0;

	*out = x->tags[x->i++];

	return 1;
}

static int hush_peer_each(void *ctx, int (*put)(void *to, const struct hush_nl_peer *item), void *to)
{
	size_t i;
	int err;

	for (i = 0; i < ARRAY_SIZE(hush_peers); i++) {
		err = put(to, &hush_peers[i]);

		if (err < 0)
			return err;
	}

	return 0;
}

static __always_inline int hush_nl_show_attrs_hosts_each(void *ctx, struct sk_buff *msg, int type)
{
	return hush_nl_peer_nest_values(msg, type, 0x0a000009);
}

static int hush_nl_show_doit(struct sk_buff *skb, struct genl_info *info)
{
	struct nlattr *tb[HUSH_A_MAX + 1];
	struct hush_tags tags = { { 0, 0 }, 0 };
	struct hush_nl_show_attrs x = {
		.tag = { hush_tag_next, &tags },
		.peers = { hush_peer_each, NULL },
	};
	int err = hush_parse(info, hush_show_nl_policy, tb);
	u32 id;

	if (err)
		return err;

	id = nla_get_u32(tb[HUSH_A_ID]);
	tags.tags[0] = id;
	tags.tags[1] = id + 1;
	x.id = id;
	x.note = id % 2 ? "odd" : NULL;
	x.peer = id % 2 ? &hush_peers[0] : NULL;

	if (id == HUSH_FAILS) {
		NL_SET_ERR_MSG(info->extack, "the handler refuses this id");

		return -ENOENT;
	}

	return hush_nl_show_do_reply(info, &x);
}

static int hush_nl_sample_doit(struct sk_buff *skb, struct genl_info *info)
{
	static const u8 blob[] = { 1, 2, 3 };
	struct hush_nl_sample_attrs x = {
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

	return hush_nl_sample_do_reply(info, &x);
}

/* The reply helper sizes its message for one page, so a large reply sizes its own. */
static int hush_data(struct genl_info *info, const struct nla_policy *policy, u8 cmd)
{
	struct nlattr *tb[HUSH_A_MAX + 1];
	struct hush_nl_blob_attrs x;
	struct sk_buff *msg;
	u32 size;
	u8 *data;
	void *hdr;
	u32 i;
	int err = hush_parse(info, policy, tb);

	if (err)
		return err;

	x.id = nla_get_u32(tb[HUSH_A_ID]);
	size = tb[HUSH_A_SIZE] ? nla_get_u32(tb[HUSH_A_SIZE]) : 0;
	data = kvmalloc(size + 1, GFP_KERNEL);

	if (!data)
		return -ENOMEM;

	for (i = 0; i < size; i++)
		data[i] = i & 0xff;

	x.data.data = data;
	x.data.len = size;

	msg = genlmsg_new(nla_total_size(size) + nla_total_size(sizeof(u32)), GFP_KERNEL);
	hdr = msg ? genlmsg_put_reply(msg, info, &hush_nl_family, 0, cmd) : NULL;
	err = hdr ? hush_nl_blob_attrs_put(msg, &x) : -ENOMEM;

	kvfree(data);

	if (err < 0) {
		nlmsg_free(msg);

		return err;
	}

	genlmsg_end(msg, hdr);

	return genlmsg_reply(msg, info);
}

static int hush_nl_blob_doit(struct sk_buff *skb, struct genl_info *info)
{
	return hush_data(info, hush_blob_nl_policy, HUSH_CMD_BLOB);
}

static int hush_nl_bulk_doit(struct sk_buff *skb, struct genl_info *info)
{
	return hush_data(info, hush_bulk_nl_policy, HUSH_CMD_BULK);
}

/* The bug that the test needs: a second reply to one do. */
static int hush_nl_twice_doit(struct sk_buff *skb, struct genl_info *info)
{
	struct nlattr *tb[HUSH_A_MAX + 1];
	struct hush_nl_twice_attrs x;
	int err = hush_parse(info, hush_twice_nl_policy, tb);

	if (err)
		return err;

	x.id = nla_get_u32(tb[HUSH_A_ID]);
	err = hush_nl_twice_do_reply(info, &x);

	return err ? err : hush_nl_twice_do_reply(info, &x);
}

static int hush_nl_list_dumpit(struct sk_buff *skb, struct netlink_callback *cb)
{
	struct hush_nl_list_attrs x;
	int err;

	for (; cb->args[0] < HUSH_LIST; cb->args[0]++) {
		x.id = cb->args[0] + 1;

		err = hush_nl_list_dump_reply(skb, cb, &x);

		if (err == -EMSGSIZE && skb->len)
			break;

		if (err < 0)
			return err;
	}

	return skb->len;
}

int hush_register(void)
{
	return genl_register_family(&hush_nl_family);
}

void hush_unregister(void)
{
	genl_unregister_family(&hush_nl_family);
}
