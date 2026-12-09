/* SPDX-License-Identifier: MIT */
/*
 * A user-space stand-in for the kernel generic netlink message writers.
 * genlmsg_reply keeps the message in the request info, so that the driver
 * can print what a handler sent.
 */
#pragma once

#include <net/netlink.h>

#define NLMSG_HDRLEN 16
#define GENL_HDRLEN 4

struct module;

#define THIS_MODULE ((struct module *)0)
#define ARRAY_SIZE(x) (sizeof(x) / sizeof((x)[0]))

#define GENL_ADMIN_PERM 1
#define GENL_UNS_ADMIN_PERM 2
#define GENL_DONT_VALIDATE_STRICT 1
#define GENL_DONT_VALIDATE_DUMP 2
#define GENL_DONT_VALIDATE_DUMP_STRICT 4

/* Set by the driver: the room of a message that genlmsg_new makes. */
static size_t __attribute__((unused)) standin_default_size = 4096;

#define NLMSG_DEFAULT_SIZE standin_default_size

struct genl_info {
	u32 snd_portid;
	u32 snd_seq;
	struct sk_buff *sent;
};

struct netlink_callback {
	struct sk_buff *skb;
	const struct nlmsghdr *nlh;
	long args[6];
};

struct genl_ops {
	int (*doit)(struct sk_buff *skb, struct genl_info *info);
	int (*start)(struct netlink_callback *cb);
	int (*dumpit)(struct sk_buff *skb, struct netlink_callback *cb);
	int (*done)(struct netlink_callback *cb);
	u8 cmd;
	u8 flags;
	u8 validate;
};

struct genl_family {
	u16 id;
	char name[16];
	unsigned int version;
	struct module *module;
	bool netnsok;
	bool parallel_ops;
	const struct genl_ops *ops;
	u8 n_ops;
	u8 resv_start_op;
};

struct genlmsghdr {
	u8 cmd;
	u8 version;
	u16 reserved;
};

static inline struct sk_buff *standin_skb(size_t size)
{
	struct sk_buff *skb = calloc(1, sizeof(*skb));

	if (!skb)
		return NULL;

	skb->data = calloc(1, size ? size : 1);

	if (!skb->data) {
		free(skb);

		return NULL;
	}

	skb->end = (unsigned int)size;

	return skb;
}

static inline struct sk_buff *genlmsg_new(size_t payload, int flags)
{
	(void)flags;

	return standin_skb(NLMSG_HDRLEN + GENL_HDRLEN + payload);
}

static inline void *genlmsg_put(struct sk_buff *skb, u32 portid, u32 seq,
				const struct genl_family *family, int flags, u8 cmd)
{
	struct nlmsghdr nlh = {
		.nlmsg_len = NLMSG_HDRLEN + GENL_HDRLEN,
		.nlmsg_type = family->id,
		.nlmsg_flags = (u16)flags,
		.nlmsg_seq = seq,
		.nlmsg_pid = portid,
	};
	struct genlmsghdr genl = { .cmd = cmd, .version = (u8)family->version };
	unsigned char *tail = skb_tail_pointer(skb);

	if (skb_tailroom(skb) < NLMSG_HDRLEN + GENL_HDRLEN)
		return NULL;

	memcpy(tail, &nlh, sizeof(nlh));
	memcpy(tail + NLMSG_HDRLEN, &genl, sizeof(genl));
	skb->len += NLMSG_HDRLEN + GENL_HDRLEN;

	return tail + NLMSG_HDRLEN + GENL_HDRLEN;
}

static inline void *genlmsg_put_reply(struct sk_buff *skb, struct genl_info *info,
				      const struct genl_family *family, int flags, u8 cmd)
{
	return genlmsg_put(skb, info->snd_portid, info->snd_seq, family, flags, cmd);
}

static inline struct nlmsghdr *standin_message(void *hdr)
{
	return (struct nlmsghdr *)((unsigned char *)hdr - GENL_HDRLEN - NLMSG_HDRLEN);
}

static inline void genlmsg_end(struct sk_buff *skb, void *hdr)
{
	struct nlmsghdr *nlh = standin_message(hdr);

	nlh->nlmsg_len = (u32)(skb_tail_pointer(skb) - (unsigned char *)nlh);
}

static inline void genlmsg_cancel(struct sk_buff *skb, void *hdr)
{
	standin_trim(skb, standin_message(hdr));
}

static inline int genlmsg_reply(struct sk_buff *skb, struct genl_info *info)
{
	info->sent = skb;

	return 0;
}
