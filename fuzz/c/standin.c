/* SPDX-License-Identifier: MIT */
/*
 * The libnl3 calls that the generated readers and writers make, for a host
 * with no libnl3: written from the netlink ABI, not from libnl3. CI links the
 * real libnl3 instead, so a difference between the two shows there.
 */

#include <stdlib.h>
#include <string.h>

#include <linux/genetlink.h>
#include <netlink/netlink.h>

#define ALIGN4(x) (((x) + 3) & ~3)

struct nl_msg {
	struct nlmsghdr *nlh;
	size_t size;
};

int nla_ok(const struct nlattr *nla, int remaining)
{
	return remaining >= (int)sizeof(*nla) && nla->nla_len >= sizeof(*nla) &&
	       nla->nla_len <= remaining;
}

struct nlattr *nla_next(const struct nlattr *nla, int *remaining)
{
	int step = ALIGN4(nla->nla_len);

	*remaining -= step;

	return (struct nlattr *)((const char *)nla + step);
}

int nla_type(const struct nlattr *nla)
{
	return nla->nla_type & 0x3fff;
}

int nla_len(const struct nlattr *nla)
{
	return nla->nla_len - NLA_HDRLEN;
}

void *nla_data(const struct nlattr *nla)
{
	return (char *)nla + NLA_HDRLEN;
}

int nla_total_size(int payload)
{
	return ALIGN4(NLA_HDRLEN + payload);
}

void *nlmsg_data(const struct nlmsghdr *nlh)
{
	return (char *)nlh + NLMSG_HDRLEN;
}

int nlmsg_datalen(const struct nlmsghdr *nlh)
{
	return (int)nlh->nlmsg_len - NLMSG_HDRLEN;
}

struct nlattr *nlmsg_attrdata(const struct nlmsghdr *nlh, int hdrlen)
{
	return (struct nlattr *)((char *)nlmsg_data(nlh) + ALIGN4(hdrlen));
}

int nlmsg_attrlen(const struct nlmsghdr *nlh, int hdrlen)
{
	int len = nlmsg_datalen(nlh) - ALIGN4(hdrlen);

	return len > 0 ? len : 0;
}

struct nl_msg *nlmsg_alloc_size(size_t max)
{
	struct nl_msg *m = calloc(1, sizeof(*m));

	if (!m)
		return NULL;

	m->size = max < NLMSG_HDRLEN ? NLMSG_HDRLEN : max;
	m->nlh = calloc(1, m->size);

	if (!m->nlh) {
		free(m);

		return NULL;
	}

	m->nlh->nlmsg_len = NLMSG_HDRLEN;

	return m;
}

void nlmsg_free(struct nl_msg *m)
{
	if (m)
		free(m->nlh);

	free(m);
}

struct nlmsghdr *nlmsg_hdr(struct nl_msg *m)
{
	return m->nlh;
}

static void *reserve(struct nl_msg *m, size_t len)
{
	size_t at = ALIGN4(m->nlh->nlmsg_len);
	size_t end = at + ALIGN4(len);

	if (end > m->size)
		return NULL;

	memset((char *)m->nlh + at, 0, end - at);

	m->nlh->nlmsg_len = (uint32_t)end;

	return (char *)m->nlh + at;
}

void *genlmsg_put(struct nl_msg *m, uint32_t port, uint32_t seq, int family, int hdrlen,
		  int flags, uint8_t cmd, uint8_t version)
{
	struct genlmsghdr *g;

	m->nlh->nlmsg_type = (uint16_t)family;
	m->nlh->nlmsg_flags = (uint16_t)flags;
	m->nlh->nlmsg_seq = seq;
	m->nlh->nlmsg_pid = port;

	g = reserve(m, GENL_HDRLEN + (size_t)hdrlen);

	if (!g)
		return NULL;

	g->cmd = cmd;
	g->version = version;

	return (char *)g + GENL_HDRLEN;
}

int nla_put(struct nl_msg *m, int attrtype, int datalen, const void *data)
{
	struct nlattr *a;

	if (datalen < 0 || datalen > 0xffff - NLA_HDRLEN)
		return -NLE_INVAL;

	a = reserve(m, NLA_HDRLEN + (size_t)datalen);

	if (!a)
		return -NLE_NOMEM;

	a->nla_len = (uint16_t)(NLA_HDRLEN + datalen);
	a->nla_type = (uint16_t)attrtype;

	if (datalen > 0)
		memcpy(nla_data(a), data, (size_t)datalen);

	return 0;
}

int nla_put_flag(struct nl_msg *m, int attrtype)
{
	return nla_put(m, attrtype, 0, NULL);
}

int nla_put_string(struct nl_msg *m, int attrtype, const char *str)
{
	return nla_put(m, attrtype, (int)strlen(str) + 1, str);
}

struct nlattr *nla_nest_start(struct nl_msg *m, int attrtype)
{
	struct nlattr *a = (struct nlattr *)((char *)m->nlh + ALIGN4(m->nlh->nlmsg_len));

	return nla_put(m, attrtype, 0, NULL) < 0 ? NULL : a;
}

int nla_nest_end_keep_empty(struct nl_msg *m, struct nlattr *start)
{
	size_t len = (size_t)((char *)m->nlh + m->nlh->nlmsg_len - (char *)start);

	if (len > 0xffff)
		return -NLE_RANGE;

	start->nla_len = (uint16_t)len;

	return 0;
}
