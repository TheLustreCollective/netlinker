#ifndef NETLINKER_H
#define NETLINKER_H

#include <errno.h>
#include <limits.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <string.h>
#include <sys/socket.h>

#include <linux/genetlink.h>
#include <linux/netlink.h>

#include <netlink/attr.h>
#include <netlink/errno.h>
#include <netlink/genl/ctrl.h>
#include <netlink/genl/genl.h>
#include <netlink/handlers.h>
#include <netlink/msg.h>
#include <netlink/netlink.h>
#include <netlink/socket.h>

#ifdef SOL_NETLINK
#define NETLINKER_SOL SOL_NETLINK
#else
#define NETLINKER_SOL 270
#endif

#define NETLINKER_TEXT 256

#define NETLINKER_REQUEST 32768

#ifndef NETLINKER_BUFFER
#define NETLINKER_BUFFER 32768
#endif

#ifndef NETLINKER_CAP_ACK
#define NETLINKER_CAP_ACK 1
#endif

/*
 * A parsed string or binary value points into the reply message. It is valid
 * until the function that got the reply returns.
 */
struct netlinker_binary {
	const void *data;
	size_t len;
};

struct netlinker_cursor {
	const struct nlattr *at;
	int rest;
};

struct netlinker_sock {
	struct nl_sock *sk;
	struct nl_cb *cb;
};

struct netlinker_error {
	int code;
	char text[NETLINKER_TEXT];
	bool cut;
	bool has_offset;
	uint32_t offset;
};

typedef int netlinker_fn(struct nlmsghdr *h, void *arg);

typedef int netlinker_attr_fn(const struct nlattr *a, int rest, void *out);

struct netlinker_state {
	netlinker_fn *fn;
	void *arg;
	struct netlinker_error *error;
	int result;
	bool done;
	bool stopped;
	bool interrupted;
};

static inline void netlinker_close(struct netlinker_sock *s)
{
	if (s->cb)
		nl_cb_put(s->cb);

	if (s->sk)
		nl_socket_free(s->sk);

	s->cb = NULL;
	s->sk = NULL;
}

static inline int netlinker_errno(int nle)
{
	switch (-nle) {
	case NLE_NOMEM:
		return -ENOMEM;
	case NLE_AGAIN:
		return -EAGAIN;
	case NLE_INTR:
		return -EINTR;
	case NLE_OBJ_NOTFOUND:
		return -ENOENT;
	default:
		return -EIO;
	}
}

static inline int netlinker_open(struct netlinker_sock *s)
{
	int on = 1;
	int err;

	if (s->sk)
		return 0;

	s->sk = nl_socket_alloc();
	s->cb = nl_cb_alloc(NL_CB_DEFAULT);

	if (!s->sk || !s->cb) {
		netlinker_close(s);

		return -ENOMEM;
	}

	err = genl_connect(s->sk);

	if (err < 0) {
		netlinker_close(s);

		return netlinker_errno(err);
	}

	nl_socket_disable_msg_peek(s->sk);

	err = nl_socket_set_msg_buf_size(s->sk, NETLINKER_BUFFER);

	if (err < 0) {
		netlinker_close(s);

		return netlinker_errno(err);
	}

	if (setsockopt(nl_socket_get_fd(s->sk), NETLINKER_SOL, NETLINK_EXT_ACK, &on, sizeof(on)) < 0 &&
	    errno != ENOPROTOOPT) {
		err = -errno;

		netlinker_close(s);

		return err;
	}

#if NETLINKER_CAP_ACK
	if (setsockopt(nl_socket_get_fd(s->sk), NETLINKER_SOL, NETLINK_CAP_ACK, &on, sizeof(on)) < 0 &&
	    errno != ENOPROTOOPT) {
		err = -errno;

		netlinker_close(s);

		return err;
	}
#endif

	return 0;
}

static inline int netlinker_family(struct netlinker_sock *s, const char *name)
{
	int id = netlinker_open(s);

	if (id < 0)
		return id;

	id = genl_ctrl_resolve(s->sk, name);

	if (id < 0) {
		netlinker_close(s);

		return netlinker_errno(id);
	}

	return id;
}

static inline bool netlinker_fits(size_t size)
{
	return size <= NETLINKER_REQUEST - NLMSG_HDRLEN - GENL_HDRLEN;
}

static inline struct nl_msg *netlinker_message(int family, uint8_t command, uint8_t version,
					       int flags, size_t size)
{
	struct nl_msg *msg;

	if (!netlinker_fits(size))
		return NULL;

	msg = nlmsg_alloc_size(NLMSG_HDRLEN + GENL_HDRLEN + size);

	if (msg && !genlmsg_put(msg, NL_AUTO_PORT, NL_AUTO_SEQ, family, 0, flags, command, version)) {
		nlmsg_free(msg);

		return NULL;
	}

	return msg;
}

static inline void netlinker_text(struct netlinker_error *e, const struct nlattr *a)
{
	const char *text = nla_data(a);
	size_t len = (size_t)nla_len(a);
	const char *end = memchr(text, '\0', len);
	size_t n = end ? (size_t)(end - text) : len;

	e->cut = n >= sizeof(e->text);

	if (e->cut)
		n = sizeof(e->text) - 1;

	memcpy(e->text, text, n);

	e->text[n] = '\0';
}

static inline void netlinker_ack(struct netlinker_error *e, const struct nlmsghdr *h, int skip)
{
	const struct nlattr *a;
	int rest;

	if (!(h->nlmsg_flags & NLM_F_ACK_TLVS) || skip < 0 || skip > nlmsg_datalen(h))
		return;

	a = nlmsg_attrdata(h, skip);
	rest = nlmsg_attrlen(h, skip);

	for (; nla_ok(a, rest); a = nla_next(a, &rest)) {
		if (nla_type(a) == NLMSGERR_ATTR_MSG)
			netlinker_text(e, a);

		if (nla_type(a) == NLMSGERR_ATTR_OFFS && nla_len(a) == (int)sizeof(e->offset)) {
			memcpy(&e->offset, nla_data(a), sizeof(e->offset));

			e->has_offset = true;
		}
	}
}

static inline int netlinker_stop(struct netlinker_state *st, int result)
{
	st->result = result;
	st->done = true;

	return NL_STOP;
}

static inline int netlinker_fail(struct netlinker_state *st, const struct nlmsghdr *h, int code,
				 int skip)
{
	st->error->code = code;

	netlinker_ack(st->error, h, skip);

	return netlinker_stop(st, code);
}

static inline int netlinker_valid(struct nl_msg *msg, void *arg)
{
	struct netlinker_state *st = arg;
	int x = st->fn ? st->fn(nlmsg_hdr(msg), st->arg) : -EPROTO;

	if (x == 0)
		return NL_OK;

	st->stopped = true;

	return netlinker_stop(st, x);
}

static inline int netlinker_finish(struct nl_msg *msg, void *arg)
{
	struct nlmsghdr *h = nlmsg_hdr(msg);
	int code = 0;

	if (nlmsg_datalen(h) >= (int)sizeof(code))
		memcpy(&code, nlmsg_data(h), sizeof(code));

	if (code < 0)
		return netlinker_fail(arg, h, code, (int)sizeof(code));

	return netlinker_stop(arg, 0);
}

static inline int netlinker_acked(struct nl_msg *msg, void *arg)
{
	(void)msg;

	return netlinker_stop(arg, 0);
}

static inline int netlinker_interrupted(struct nl_msg *msg, void *arg)
{
	struct netlinker_state *st = arg;

	(void)msg;

	st->interrupted = true;

	return NL_OK;
}

static inline int netlinker_failed(struct sockaddr_nl *who, struct nlmsgerr *e, void *arg)
{
	const struct nlmsghdr *h = (const struct nlmsghdr *)((const char *)e - NLMSG_HDRLEN);
	int request = h->nlmsg_flags & NLM_F_CAPPED ? (int)sizeof(e->msg)
						    : (int)NLMSG_ALIGN(e->msg.nlmsg_len);

	(void)who;

	return netlinker_fail(arg, h, e->error < 0 ? e->error : -EPROTO,
			      (int)sizeof(e->error) + request);
}

static inline int netlinker_bind(struct nl_cb *cb, struct netlinker_state *st)
{
	if (nl_cb_set(cb, NL_CB_VALID, NL_CB_CUSTOM, netlinker_valid, st) < 0 ||
	    nl_cb_set(cb, NL_CB_FINISH, NL_CB_CUSTOM, netlinker_finish, st) < 0 ||
	    nl_cb_set(cb, NL_CB_ACK, NL_CB_CUSTOM, netlinker_acked, st) < 0 ||
	    nl_cb_set(cb, NL_CB_DUMP_INTR, NL_CB_CUSTOM, netlinker_interrupted, st) < 0 ||
	    nl_cb_err(cb, NL_CB_CUSTOM, netlinker_failed, st) < 0)
		return -EINVAL;

	return 0;
}

static inline int netlinker_call(struct netlinker_sock *s, struct nl_msg *msg, netlinker_fn *fn,
				 void *arg, struct netlinker_error *e, bool sized)
{
	struct netlinker_state st = { fn, arg, e, 0, false, false, false };
	int err;

	memset(e, 0, sizeof(*e));

	if (!msg)
		return -ENOMEM;

	err = netlinker_open(s);

	if (err < 0) {
		nlmsg_free(msg);

		return err;
	}

	if (sized)
		nl_socket_enable_msg_peek(s->sk);

	if (netlinker_bind(s->cb, &st) < 0) {
		nlmsg_free(msg);
		netlinker_close(s);

		return -EINVAL;
	}

	err = nl_send_auto(s->sk, msg);

	nlmsg_free(msg);

	while (err >= 0 && !st.done) {
		err = nl_recvmsgs_report(s->sk, s->cb);

		if (sized && err == 0) {
			st.stopped = true;

			netlinker_stop(&st, -EPROTO);
		}
	}

	if (!st.done || st.stopped)
		netlinker_close(s);
	else
		nl_socket_disable_msg_peek(s->sk);

	if (!st.done)
		return netlinker_errno(err);

	if (st.result != 0)
		return st.result;

	return st.interrupted ? -EINTR : 0;
}

static inline int netlinker_request(struct netlinker_sock *s, struct nl_msg *msg,
				    netlinker_fn *fn, void *arg, struct netlinker_error *e)
{
	return netlinker_call(s, msg, fn, arg, e, false);
}

static inline int netlinker_request_sized(struct netlinker_sock *s, struct nl_msg *msg,
					  netlinker_fn *fn, void *arg, struct netlinker_error *e)
{
	return netlinker_call(s, msg, fn, arg, e, true);
}

static inline int netlinker_drop(struct nl_msg *msg, struct netlinker_error *e)
{
	memset(e, 0, sizeof(*e));

	if (msg)
		nlmsg_free(msg);

	return -EMSGSIZE;
}

static inline int netlinker_walk(const struct nlattr *a, int rest, netlinker_attr_fn *each,
				 void *out)
{
	for (; nla_ok(a, rest); a = nla_next(a, &rest)) {
		int err = each(a, rest, out);

		if (err < 0)
			return err;
	}

	return rest > 0 ? -EPROTO : 0;
}

static inline int netlinker_parse(const struct nlmsghdr *h, netlinker_attr_fn *each, void *out)
{
	if (nlmsg_datalen(h) < (int)GENL_HDRLEN)
		return -EPROTO;

	return netlinker_walk(nlmsg_attrdata(h, GENL_HDRLEN), nlmsg_attrlen(h, GENL_HDRLEN), each,
			      out);
}

static inline int netlinker_parse_nest(const struct nlattr *nest, netlinker_attr_fn *each,
				       void *out)
{
	return netlinker_walk(nla_data(nest), nla_len(nest), each, out);
}

static inline int netlinker_fixed(const struct nlattr *a, void *out, size_t size)
{
	if (nla_len(a) != (int)size)
		return -EPROTO;

	memcpy(out, nla_data(a), size);

	return 0;
}

static inline int netlinker_be16(const struct nlattr *a, uint16_t *out)
{
	unsigned char b[2];
	int err = netlinker_fixed(a, b, sizeof(b));

	if (err < 0)
		return err;

	*out = (uint16_t)((unsigned int)b[0] << 8 | b[1]);

	return 0;
}

static inline int netlinker_be32(const struct nlattr *a, uint32_t *out)
{
	unsigned char b[4];
	int err = netlinker_fixed(a, b, sizeof(b));

	if (err < 0)
		return err;

	*out = (uint32_t)b[0] << 24 | (uint32_t)b[1] << 16 | (uint32_t)b[2] << 8 | b[3];

	return 0;
}

static inline int netlinker_uint(const struct nlattr *a, uint64_t *out)
{
	uint32_t small;

	if (nla_len(a) != (int)sizeof(small))
		return netlinker_fixed(a, out, sizeof(*out));

	memcpy(&small, nla_data(a), sizeof(small));

	*out = small;

	return 0;
}

static inline int netlinker_sint(const struct nlattr *a, int64_t *out)
{
	int32_t small;

	if (nla_len(a) != (int)sizeof(small))
		return netlinker_fixed(a, out, sizeof(*out));

	memcpy(&small, nla_data(a), sizeof(small));

	*out = small;

	return 0;
}

static inline int netlinker_flag(const struct nlattr *a)
{
	return nla_len(a) == 0 ? 0 : -EPROTO;
}

static inline int netlinker_string(const struct nlattr *a, const char **out)
{
	const char *text = nla_data(a);
	int len = nla_len(a);

	if (len < 1 || text[len - 1] != '\0' || memchr(text, '\0', (size_t)len - 1))
		return -EPROTO;

	*out = text;

	return 0;
}

static inline int netlinker_binary(const struct nlattr *a, struct netlinker_binary *out)
{
	out->data = nla_data(a);
	out->len = (size_t)nla_len(a);

	return 0;
}

static inline int netlinker_nested(const struct nlattr *a, const struct nlattr **out)
{
	*out = a;

	return 0;
}

static inline int netlinker_mark(struct netlinker_cursor *c, const struct nlattr *a, int rest)
{
	if (!c->at) {
		c->at = a;
		c->rest = rest;
	}

	return 0;
}

static inline const struct nlattr *netlinker_next(struct netlinker_cursor *c, int type)
{
	while (c->at && nla_ok(c->at, c->rest)) {
		const struct nlattr *a = c->at;

		c->at = nla_next(a, &c->rest);

		if (nla_type(a) == type)
			return a;
	}

	c->at = NULL;

	return NULL;
}

static inline bool netlinker_within(int64_t x, int64_t min, int64_t max)
{
	return x >= min && x <= max;
}

static inline bool netlinker_uwithin(uint64_t x, uint64_t min, uint64_t max)
{
	return x >= min && x <= max;
}

static inline bool netlinker_masked(uint64_t x, uint64_t mask)
{
	return (x & ~mask) == 0;
}

static inline size_t netlinker_add(size_t n, size_t len)
{
	if (n > NETLINKER_REQUEST || len > NETLINKER_REQUEST)
		return SIZE_MAX;

	return n + (size_t)nla_total_size((int)len);
}

static inline int netlinker_put(struct nl_msg *m, int type, const void *data, size_t len)
{
	return len > INT_MAX || nla_put(m, type, (int)len, data) < 0 ? -EMSGSIZE : 0;
}

static inline int netlinker_put_flag(struct nl_msg *m, int type)
{
	return nla_put_flag(m, type) < 0 ? -EMSGSIZE : 0;
}

static inline int netlinker_put_string(struct nl_msg *m, int type, const char *x)
{
	return nla_put_string(m, type, x) < 0 ? -EMSGSIZE : 0;
}

static inline int netlinker_put_be16(struct nl_msg *m, int type, uint16_t x)
{
	unsigned char b[2];

	b[0] = (unsigned char)(x >> 8);
	b[1] = (unsigned char)x;

	return netlinker_put(m, type, b, sizeof(b));
}

static inline int netlinker_put_be32(struct nl_msg *m, int type, uint32_t x)
{
	unsigned char b[4];

	b[0] = (unsigned char)(x >> 24);
	b[1] = (unsigned char)(x >> 16);
	b[2] = (unsigned char)(x >> 8);
	b[3] = (unsigned char)x;

	return netlinker_put(m, type, b, sizeof(b));
}

static inline int netlinker_put_uint(struct nl_msg *m, int type, uint64_t x)
{
	uint32_t small = (uint32_t)x;

	if (x > UINT32_MAX)
		return netlinker_put(m, type, &x, sizeof(x));

	return netlinker_put(m, type, &small, sizeof(small));
}

static inline int netlinker_put_sint(struct nl_msg *m, int type, int64_t x)
{
	int32_t small = (int32_t)x;

	if (x < INT32_MIN || x > INT32_MAX)
		return netlinker_put(m, type, &x, sizeof(x));

	return netlinker_put(m, type, &small, sizeof(small));
}

static inline struct nlattr *netlinker_nest(struct nl_msg *m, int type)
{
	struct nlattr *a = nla_nest_start(m, type);

	if (a)
		a->nla_type |= NLA_F_NESTED;

	return a;
}

static inline int netlinker_nest_end(struct nl_msg *m, struct nlattr *a)
{
	return nla_nest_end_keep_empty(m, a) < 0 ? -EMSGSIZE : 0;
}

#endif /* NETLINKER_H */
