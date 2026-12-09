/* SPDX-License-Identifier: MIT */
/*
 * A user-space stand-in for the kernel attribute writers. It keeps the
 * documented behaviour that the generated reply writers depend on: a put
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
#define NLA_HDRLEN 4
#define NLA_ALIGN(n) (((n) + 3) & ~3u)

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
	NLA_U8 = 1,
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

#define NLA_POLICY_NESTED(p) { .type = NLA_NESTED, .nested = p }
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
