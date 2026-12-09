/* SPDX-License-Identifier: MIT */
/*
 * A user-space stand-in for the kernel attribute writers. It keeps the
 * documented behavior that the generated reply writers depend on: a put
 * that does not fit gives -EMSGSIZE and writes nothing, a cancel trims the
 * message back to the mark.
 */
#pragma once

#include <errno.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

typedef uint8_t u8;
typedef uint16_t u16;
typedef uint32_t u32;
typedef uint64_t u64;
typedef int8_t s8;
typedef int16_t s16;
typedef int32_t s32;
typedef int64_t s64;
typedef uint16_t __be16;
typedef uint32_t __be32;

#ifndef __always_inline
#define __always_inline inline __attribute__((__always_inline__))
#endif

#define U8_MAX UINT8_MAX
#define U16_MAX UINT16_MAX
#define U32_MAX UINT32_MAX
#define U64_MAX UINT64_MAX
#define S8_MIN INT8_MIN
#define S8_MAX INT8_MAX
#define S16_MIN INT16_MIN
#define S16_MAX INT16_MAX
#define S32_MIN INT32_MIN
#define S32_MAX INT32_MAX
#define S64_MIN INT64_MIN
#define S64_MAX INT64_MAX

#define GFP_KERNEL 0
#define NLM_F_MULTI 2
#define NLA_F_NESTED 0x8000
#define NLA_F_NET_BYTEORDER 0x4000
#define NLA_TYPE_MASK ~(NLA_F_NESTED | NLA_F_NET_BYTEORDER)
#define NLA_HDRLEN 4
#define NLA_ALIGN(n) (((n) + 3) & ~3u)
#define NLMSG_HDRLEN 16
#define NLMSG_ALIGN(n) (((n) + 3) & ~3u)

/* Set by the driver: 1 for a host with no fast unaligned access. */
static int standin_strict_alignment;

struct sk_buff {
	unsigned char *data;
	unsigned int len;
	unsigned int end;
	struct {
		u32 portid;
	} cb;
};

#define NETLINK_CB(skb) ((skb)->cb)

struct nlattr {
	u16 nla_len;
	u16 nla_type;
};

struct nlmsghdr {
	u32 nlmsg_len;
	u16 nlmsg_type;
	u16 nlmsg_flags;
	u32 nlmsg_seq;
	u32 nlmsg_pid;
};

struct netlink_range_validation {
	u64 min;
	u64 max;
};

struct netlink_range_validation_signed {
	s64 min;
	s64 max;
};

struct nla_policy {
	int type;
	int len;
	int min;
	int max;
	unsigned long mask;
	const struct nla_policy *nested;
	const struct netlink_range_validation *range;
	const struct netlink_range_validation_signed *range_signed;
};

enum {
	NLA_UNSPEC,
	NLA_U8,
	NLA_U16,
	NLA_U32,
	NLA_U64,
	NLA_S8,
	NLA_S16,
	NLA_S32,
	NLA_S64,
	NLA_UINT,
	NLA_SINT,
	NLA_BE16,
	NLA_BE32,
	NLA_FLAG,
	NLA_NUL_STRING,
	NLA_BINARY,
	NLA_NESTED,
};

#define NLA_POLICY_NESTED(p) { .type = NLA_NESTED, .len = (int)(sizeof(p) / sizeof((p)[0])) - 1, .nested = p }
#define NLA_POLICY_MIN(t, n) { .type = t, .min = n }
#define NLA_POLICY_MAX(t, n) { .type = t, .max = n }
#define NLA_POLICY_RANGE(t, a, b) { .type = t, .min = a, .max = b }
#define NLA_POLICY_FULL_RANGE(t, r) { .type = t, .range = r }
#define NLA_POLICY_FULL_RANGE_SIGNED(t, r) { .type = t, .range_signed = r }
#define NLA_POLICY_MASK(t, m) { .type = t, .mask = m }
#define NLA_POLICY_MIN_LEN(n) { .type = NLA_BINARY, .min = n }
#define NLA_POLICY_EXACT_LEN(n) { .type = NLA_BINARY, .min = n, .max = n }

static inline unsigned int skb_tailroom(const struct sk_buff *skb)
{
	return skb->end - skb->len;
}

static inline unsigned char *skb_tail_pointer(const struct sk_buff *skb)
{
	return skb->data + skb->len;
}

static inline void standin_trim(struct sk_buff *skb, const void *mark)
{
	skb->len = (unsigned int)((const unsigned char *)mark - skb->data);
}

static inline void standin_attr(struct sk_buff *skb, int type, int len, const void *data)
{
	struct nlattr header = { .nla_len = (u16)(NLA_HDRLEN + len), .nla_type = (u16)type };
	unsigned int total = NLA_ALIGN(NLA_HDRLEN + (unsigned int)len);
	unsigned char *tail = skb_tail_pointer(skb);

	memset(tail, 0, total);
	memcpy(tail, &header, sizeof(header));

	if (len > 0)
		memcpy(tail + NLA_HDRLEN, data, (size_t)len);

	skb->len += total;
}

static inline int nla_put(struct sk_buff *skb, int type, int len, const void *data)
{
	if (skb_tailroom(skb) < NLA_ALIGN(NLA_HDRLEN + (unsigned int)len))
		return -EMSGSIZE;

	standin_attr(skb, type, len, data);

	return 0;
}

static inline int nla_put_u8(struct sk_buff *skb, int type, u8 v)
{
	return nla_put(skb, type, sizeof(v), &v);
}

static inline int nla_put_u16(struct sk_buff *skb, int type, u16 v)
{
	return nla_put(skb, type, sizeof(v), &v);
}

static inline int nla_put_u32(struct sk_buff *skb, int type, u32 v)
{
	return nla_put(skb, type, sizeof(v), &v);
}

static inline int nla_put_be16(struct sk_buff *skb, int type, __be16 v)
{
	return nla_put(skb, type, sizeof(v), &v);
}

static inline int nla_put_be32(struct sk_buff *skb, int type, __be32 v)
{
	return nla_put(skb, type, sizeof(v), &v);
}

static inline int nla_put_flag(struct sk_buff *skb, int type)
{
	return nla_put(skb, type, 0, NULL);
}

static inline int nla_put_string(struct sk_buff *skb, int type, const char *v)
{
	return nla_put(skb, type, (int)strlen(v) + 1, v);
}

/* The payload of a 64-bit attribute starts 4 bytes after its header. */
static inline bool standin_needs_pad(const struct sk_buff *skb)
{
	return standin_strict_alignment && ((uintptr_t)skb_tail_pointer(skb) % 8) == 0;
}

static inline int nla_put_u64_64bit(struct sk_buff *skb, int type, u64 v, int pad)
{
	unsigned int total = NLA_ALIGN(NLA_HDRLEN + sizeof(v));

	if (standin_strict_alignment)
		total += NLA_HDRLEN;

	if (skb_tailroom(skb) < total)
		return -EMSGSIZE;

	if (standin_needs_pad(skb))
		standin_attr(skb, pad, 0, NULL);

	standin_attr(skb, type, sizeof(v), &v);

	return 0;
}

static inline struct nlattr *nla_nest_start(struct sk_buff *skb, int type)
{
	struct nlattr *start = (struct nlattr *)skb_tail_pointer(skb);

	if (nla_put(skb, type | NLA_F_NESTED, 0, NULL) < 0)
		return NULL;

	return start;
}

static inline int nla_nest_end(struct sk_buff *skb, struct nlattr *start)
{
	start->nla_len = (u16)(skb_tail_pointer(skb) - (unsigned char *)start);

	return (int)skb->len;
}

static inline void nla_nest_cancel(struct sk_buff *skb, struct nlattr *start)
{
	standin_trim(skb, start);
}

static inline __be16 cpu_to_be16(u16 x)
{
	unsigned char b[2] = { (unsigned char)(x >> 8), (unsigned char)x };
	__be16 out;

	memcpy(&out, b, sizeof(out));

	return out;
}

static inline __be32 cpu_to_be32(u32 x)
{
	unsigned char b[4] = {
		(unsigned char)(x >> 24),
		(unsigned char)(x >> 16),
		(unsigned char)(x >> 8),
		(unsigned char)x,
	};
	__be32 out;

	memcpy(&out, b, sizeof(out));

	return out;
}

static inline void nlmsg_free(struct sk_buff *skb)
{
	free(skb->data);
	free(skb);
}

/*
 * The calls of the request readers. The parse keeps the rules of the liberal
 * parse of Linux 4.12: an attribute with a type above the max is skipped, a
 * value shorter than its type is refused, and the min, max and mask of a
 * policy are not checked. A nested policy is checked as Linux 4.20 and later
 * check it.
 */
struct netlink_ext_ack {
	const char *_msg;
	const struct nlattr *bad_attr;
};

#define NL_SET_BAD_ATTR(extack, attr)			\
	do {						\
		if (extack)				\
			(extack)->bad_attr = (attr);	\
	} while (0)

#define NL_SET_ERR_MSG(extack, msg)		\
	do {					\
		if (extack)			\
			(extack)->_msg = (msg);	\
	} while (0)

static inline int nla_type(const struct nlattr *nla)
{
	return nla->nla_type & NLA_TYPE_MASK;
}

static inline void *nla_data(const struct nlattr *nla)
{
	return (unsigned char *)nla + NLA_HDRLEN;
}

static inline int nla_len(const struct nlattr *nla)
{
	return nla->nla_len - NLA_HDRLEN;
}

static inline int nla_ok(const struct nlattr *nla, int remaining)
{
	return remaining >= (int)sizeof(*nla) && nla->nla_len >= sizeof(*nla) &&
	       nla->nla_len <= remaining;
}

static inline struct nlattr *nla_next(const struct nlattr *nla, int *remaining)
{
	unsigned int total = NLA_ALIGN(nla->nla_len);

	*remaining -= (int)total;

	return (struct nlattr *)((unsigned char *)nla + total);
}

#define nla_for_each_attr(pos, head, len, rem) \
	for (pos = head, rem = len; nla_ok(pos, rem); pos = nla_next(pos, &(rem)))

#define STANDIN_GET(name, type)						\
	static inline type nla_get_##name(const struct nlattr *nla)	\
	{								\
		type v;							\
									\
		memcpy(&v, nla_data(nla), sizeof(v));			\
									\
		return v;						\
	}

STANDIN_GET(u8, u8)
STANDIN_GET(u16, u16)
STANDIN_GET(u32, u32)
STANDIN_GET(u64, u64)
STANDIN_GET(s8, s8)
STANDIN_GET(s16, s16)
STANDIN_GET(s32, s32)
STANDIN_GET(s64, s64)
STANDIN_GET(be16, __be16)
STANDIN_GET(be32, __be32)

static inline u64 nla_get_uint(const struct nlattr *nla)
{
	if (nla_len(nla) == sizeof(u32))
		return nla_get_u32(nla);

	return nla_get_u64(nla);
}

static inline s64 nla_get_sint(const struct nlattr *nla)
{
	if (nla_len(nla) == sizeof(s32))
		return nla_get_s32(nla);

	return nla_get_s64(nla);
}

static inline u16 be16_to_cpu(__be16 x)
{
	unsigned char b[2];

	memcpy(b, &x, sizeof(b));

	return (u16)(b[0] << 8 | b[1]);
}

static inline u32 be32_to_cpu(__be32 x)
{
	unsigned char b[4];

	memcpy(b, &x, sizeof(b));

	return (u32)b[0] << 24 | (u32)b[1] << 16 | (u32)b[2] << 8 | b[3];
}

static inline int standin_min_len(int type)
{
	switch (type) {
	case NLA_U8:
	case NLA_S8:
		return 1;
	case NLA_U16:
	case NLA_S16:
	case NLA_BE16:
		return 2;
	case NLA_U32:
	case NLA_S32:
	case NLA_BE32:
		return 4;
	case NLA_U64:
	case NLA_S64:
		return 8;
	}

	return 0;
}

static inline int standin_parse(struct nlattr **tb, int maxtype, const struct nlattr *head, int len,
				const struct nla_policy *policy, struct netlink_ext_ack *extack);

static inline int standin_string(const struct nlattr *nla, const struct nla_policy *pt)
{
	const char *s = nla_data(nla);
	int len = nla_len(nla);
	int n = pt->len && pt->len + 1 < len ? pt->len + 1 : len;

	if (!n || !memchr(s, '\0', (size_t)n))
		return -EINVAL;

	if (s[len - 1] == '\0')
		len--;

	return pt->len && len > pt->len ? -ERANGE : 0;
}

static inline int standin_validate(const struct nlattr *nla, const struct nla_policy *pt,
				   struct netlink_ext_ack *extack)
{
	int len = nla_len(nla);

	switch (pt->type) {
	case NLA_FLAG:
		return len > 0 ? -ERANGE : 0;
	case NLA_NUL_STRING:
		return standin_string(nla, pt);
	case NLA_BINARY:
		return pt->len && len > pt->len ? -ERANGE : 0;
	case NLA_NESTED:
		if (len == 0)
			return 0;

		if (len < NLA_HDRLEN)
			return -ERANGE;

		return pt->nested ? standin_parse(NULL, pt->len, nla_data(nla), len, pt->nested, extack) : 0;
	case NLA_UINT:
	case NLA_SINT:
		return len == 4 || len == 8 ? 0 : -ERANGE;
	}

	return len < standin_min_len(pt->type) ? -ERANGE : 0;
}

static inline int standin_parse(struct nlattr **tb, int maxtype, const struct nlattr *head, int len,
				const struct nla_policy *policy, struct netlink_ext_ack *extack)
{
	const struct nlattr *nla;
	int rem = len;
	int err;

	if (tb)
		memset(tb, 0, sizeof(*tb) * (size_t)(maxtype + 1));

	for (nla = head; nla_ok(nla, rem); nla = nla_next(nla, &rem)) {
		int type = nla_type(nla);

		if (type <= 0 || type > maxtype)
			continue;

		err = standin_validate(nla, &policy[type], extack);

		if (err < 0) {
			if (extack && !extack->bad_attr)
				extack->bad_attr = nla;

			return err;
		}

		if (tb)
			tb[type] = (struct nlattr *)nla;
	}

	return 0;
}

static inline struct nlattr *nlmsg_attrdata(const struct nlmsghdr *nlh, int hdrlen)
{
	return (struct nlattr *)((unsigned char *)nlh + NLMSG_HDRLEN + NLMSG_ALIGN((unsigned int)hdrlen));
}

static inline int nlmsg_attrlen(const struct nlmsghdr *nlh, int hdrlen)
{
	return (int)(nlh->nlmsg_len - NLMSG_HDRLEN - NLMSG_ALIGN((unsigned int)hdrlen));
}

static inline int nlmsg_parse(const struct nlmsghdr *nlh, int hdrlen, struct nlattr *tb[], int maxtype,
			      const struct nla_policy *policy, struct netlink_ext_ack *extack)
{
	if (nlh->nlmsg_len < NLMSG_HDRLEN + NLMSG_ALIGN((unsigned int)hdrlen))
		return -EINVAL;

	return standin_parse(tb, maxtype, nlmsg_attrdata(nlh, hdrlen), nlmsg_attrlen(nlh, hdrlen), policy,
			     extack);
}

static inline int nla_parse_nested(struct nlattr *tb[], int maxtype, const struct nlattr *nla,
				   const struct nla_policy *policy, struct netlink_ext_ack *extack)
{
	return standin_parse(tb, maxtype, nla_data(nla), nla_len(nla), policy, extack);
}
