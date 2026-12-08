#ifndef NETLINKER_H
#define NETLINKER_H

#include <errno.h>
#include <limits.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/types.h>
#include <sys/uio.h>

#include <linux/genetlink.h>
#include <linux/netlink.h>

#include <netlink/attr.h>
#include <netlink/errno.h>
#include <netlink/genl/ctrl.h>
#include <netlink/genl/genl.h>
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

#ifndef NETLINKER_DO_ACK
#define NETLINKER_DO_ACK 0
#endif

/* The flags of a do request with a reply: the reply ends it, not an ACK. */
#if NETLINKER_DO_ACK
#define NETLINKER_REPLY NLM_F_ACK
#else
#define NETLINKER_REPLY 0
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

/*
 * The request message and the receive buffer are made when the socket opens,
 * and each request uses them again. The buffer keeps the NETLINKER_BUFFER of
 * the file that opened the socket.
 */
struct netlinker_io {
	struct nl_msg *msg;
	uint32_t seq;
	size_t size;
	uint32_t buffer[];
};

struct netlinker_sock {
	struct nl_sock *sk;
	struct netlinker_io *io;
};

struct netlinker_error {
	int code;
	char text[NETLINKER_TEXT];
	bool cut;
	bool has_offset;
	uint32_t offset;
	bool interrupted;
};

typedef int netlinker_fn(struct nlmsghdr *h, void *arg);

typedef int netlinker_attr_fn(const struct nlattr *a, int rest, void *out);

struct netlinker_state {
	netlinker_fn *fn;
	void *arg;
	struct netlinker_error *error;
	int result;
	bool single;
	bool done;
	bool stopped;
};

static inline void netlinker_close(struct netlinker_sock *s)
{
	if (s->io && s->io->msg)
		nlmsg_free(s->io->msg);

	if (s->sk)
		nl_socket_free(s->sk);

	free(s->io);

	s->sk = NULL;
	s->io = NULL;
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

static inline int netlinker_os(int code)
{
	switch (code) {
	case ENOMEM:
	case ENOBUFS:
		return -ENOMEM;
	case EAGAIN:
		return -EAGAIN;
	default:
		return -EIO;
	}
}

static inline int netlinker_option(struct netlinker_sock *s, int name)
{
	int on = 1;
	int err;

	if (setsockopt(nl_socket_get_fd(s->sk), NETLINKER_SOL, name, &on, sizeof(on)) == 0 ||
	    errno == ENOPROTOOPT)
		return 0;

	err = -errno;

	netlinker_close(s);

	return err;
}

static inline int netlinker_buffers(struct netlinker_sock *s)
{
	size_t size = (NETLINKER_BUFFER + 3) / 4 * 4;

	s->io = calloc(1, sizeof(*s->io) + size);

	if (s->io) {
		s->io->size = size;
		s->io->msg = nlmsg_alloc_size(NETLINKER_REQUEST);
	}

	if (!s->io || !s->io->msg) {
		netlinker_close(s);

		return -ENOMEM;
	}

	return 0;
}

/* A socket that the caller connected itself only gets the buffers. */
static inline int netlinker_open(struct netlinker_sock *s)
{
	int err;

	if (s->sk)
		return s->io ? 0 : netlinker_buffers(s);

	s->sk = nl_socket_alloc();

	if (!s->sk)
		return -ENOMEM;

	err = netlinker_buffers(s);

	if (err < 0)
		return err;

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

	err = netlinker_option(s, NETLINK_EXT_ACK);

#if NETLINKER_CAP_ACK
	if (err == 0)
		err = netlinker_option(s, NETLINK_CAP_ACK);
#endif

	return err;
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

	return 0;
}

static inline int netlinker_fail(struct netlinker_state *st, const struct nlmsghdr *h, int code,
				 int skip)
{
	st->error->code = code;

	netlinker_ack(st->error, h, skip);

	return netlinker_stop(st, code);
}

static inline int netlinker_valid(struct netlinker_state *st, struct nlmsghdr *h)
{
	int x = st->fn ? st->fn(h, st->arg) : -EPROTO;

	if (x != 0) {
		st->stopped = true;

		return netlinker_stop(st, x);
	}

	if (st->single && !(h->nlmsg_flags & NLM_F_MULTI))
		return netlinker_stop(st, 0);

	return 0;
}

static inline int netlinker_finish(struct netlinker_state *st, const struct nlmsghdr *h)
{
	int code = 0;

	if (nlmsg_datalen(h) >= (int)sizeof(code))
		memcpy(&code, nlmsg_data(h), sizeof(code));

	if (code < 0)
		return netlinker_fail(st, h, code, (int)sizeof(code));

	return netlinker_stop(st, 0);
}

static inline int netlinker_failed(struct netlinker_state *st, const struct nlmsghdr *h)
{
	const struct nlmsgerr *e = nlmsg_data(h);
	int request;

	if (nlmsg_datalen(h) < (int)sizeof(*e))
		return -EIO;

	if (e->error == 0)
		return netlinker_stop(st, 0);

	request = h->nlmsg_flags & NLM_F_CAPPED ? (int)sizeof(e->msg)
						: (int)NLMSG_ALIGN(e->msg.nlmsg_len);

	return netlinker_fail(st, h, e->error < 0 ? e->error : -EPROTO,
			      (int)sizeof(e->error) + request);
}

static inline int netlinker_dispatch(struct netlinker_state *st, struct nlmsghdr *h)
{
	if (h->nlmsg_flags & NLM_F_DUMP_INTR)
		st->error->interrupted = true;

	switch (h->nlmsg_type) {
	case NLMSG_NOOP:
		return 0;
	case NLMSG_DONE:
		return netlinker_finish(st, h);
	case NLMSG_ERROR:
		return netlinker_failed(st, h);
	case NLMSG_OVERRUN:
		return -EIO;
	default:
		return netlinker_valid(st, h);
	}
}

static inline int netlinker_send(struct netlinker_sock *s, struct nlmsghdr *h)
{
	struct sockaddr_nl peer;
	ssize_t n;

	memset(&peer, 0, sizeof(peer));
	peer.nl_family = AF_NETLINK;
	peer.nl_pid = nl_socket_get_peer_port(s->sk);

	s->io->seq = s->io->seq + 1 ? s->io->seq + 1 : 1;

	h->nlmsg_flags |= NLM_F_REQUEST;
	h->nlmsg_seq = s->io->seq;
	h->nlmsg_pid = nl_socket_get_local_port(s->sk);

	do
		n = sendto(nl_socket_get_fd(s->sk), h, h->nlmsg_len, 0,
			   (const struct sockaddr *)&peer, sizeof(peer));
	while (n < 0 && errno == EINTR);

	return n < 0 ? netlinker_os(errno) : 0;
}

/*
 * The length of the datagram, or a negative error. A datagram from a socket
 * that is not the peer of the socket is an error.
 */
static inline ssize_t netlinker_recv(struct netlinker_sock *s, void *data, size_t size, int flags)
{
	struct sockaddr_nl who;
	struct iovec v = { data, size };
	struct msghdr m;
	ssize_t n;

	memset(&who, 0, sizeof(who));
	memset(&m, 0, sizeof(m));
	m.msg_name = &who;
	m.msg_namelen = sizeof(who);
	m.msg_iov = &v;
	m.msg_iovlen = 1;

	do
		n = recvmsg(nl_socket_get_fd(s->sk), &m, flags);
	while (n < 0 && errno == EINTR);

	if (n < 0)
		return netlinker_os(errno);

	if (who.nl_pid != nl_socket_get_peer_port(s->sk) ||
	    (m.msg_flags & MSG_TRUNC && !(flags & MSG_TRUNC)))
		return -EIO;

	return n;
}

/*
 * A message that is not for the request is an error. A datagram with no
 * message ends a sized read with -EPROTO; a fixed read reads on.
 */
static inline int netlinker_messages(struct netlinker_sock *s, struct netlinker_state *st,
				     struct nlmsghdr *h, int rest, bool sized)
{
	uint32_t port = nl_socket_get_local_port(s->sk);

	if (sized && !nlmsg_ok(h, rest))
		return -EPROTO;

	for (; !st->done && nlmsg_ok(h, rest); h = nlmsg_next(h, &rest)) {
		int err;

		if (h->nlmsg_seq != s->io->seq || h->nlmsg_pid != port)
			return -EIO;

		err = netlinker_dispatch(st, h);

		if (err < 0)
			return err;
	}

	return 0;
}

/* A sized read takes a datagram above the buffer into a buffer of its own size. */
static inline int netlinker_datagram(struct netlinker_sock *s, struct netlinker_state *st,
				     bool sized)
{
	void *own = NULL;
	void *data = s->io->buffer;
	size_t size = s->io->size;
	ssize_t n;
	int err;

	if (sized) {
		n = netlinker_recv(s, NULL, 0, MSG_PEEK | MSG_TRUNC);

		if (n < 0)
			return (int)n;

		if ((size_t)n > size) {
			size = (size_t)n;
			own = malloc(size);

			if (!own)
				return -ENOMEM;

			data = own;
		}
	}

	n = netlinker_recv(s, data, size, 0);
	err = n < 0 ? (int)n : netlinker_messages(s, st, data, (int)n, sized);

	free(own);

	return err;
}

static inline int netlinker_exchange(struct netlinker_sock *s, struct nlmsghdr *h,
				     netlinker_fn *fn, void *arg, struct netlinker_error *e,
				     bool sized)
{
	struct netlinker_state st = { fn, arg, e, 0, false, false, false };
	bool dump = (h->nlmsg_flags & NLM_F_DUMP) == NLM_F_DUMP;
	int err;

	if (!fn && !dump)
		h->nlmsg_flags |= NLM_F_ACK;

	st.single = !dump && !(h->nlmsg_flags & NLM_F_ACK);

	err = netlinker_send(s, h);

	while (err == 0 && !st.done)
		err = netlinker_datagram(s, &st, sized);

	if (!st.done || st.stopped)
		netlinker_close(s);

	if (!st.done)
		return err;

	if (st.result != 0)
		return st.result;

	return e->interrupted ? -EINTR : 0;
}

static inline bool netlinker_fits(size_t size)
{
	return size <= NETLINKER_REQUEST - NLMSG_HDRLEN - GENL_HDRLEN;
}

/*
 * Clears the error, opens the socket if it is closed, and starts a request of
 * size bytes of attributes in the message of the socket. The caller adds the
 * attributes to *out and then calls netlinker_run or netlinker_run_sized.
 */
static inline int netlinker_start(struct netlinker_sock *s, int family, uint8_t command,
				  uint8_t version, int flags, size_t size,
				  struct netlinker_error *e, struct nl_msg **out)
{
	struct nlmsghdr *h;
	int err;

	memset(e, 0, sizeof(*e));

	if (!netlinker_fits(size))
		return -EMSGSIZE;

	err = netlinker_open(s);

	if (err < 0)
		return err;

	h = nlmsg_hdr(s->io->msg);

	memset(h, 0, NLMSG_HDRLEN + GENL_HDRLEN);
	h->nlmsg_len = NLMSG_HDRLEN;

	if (!genlmsg_put(s->io->msg, NL_AUTO_PORT, NL_AUTO_SEQ, family, 0, flags, command, version))
		return -EMSGSIZE;

	*out = s->io->msg;

	return 0;
}

static inline int netlinker_run(struct netlinker_sock *s, netlinker_fn *fn, void *arg,
				struct netlinker_error *e)
{
	return netlinker_exchange(s, nlmsg_hdr(s->io->msg), fn, arg, e, false);
}

static inline int netlinker_run_sized(struct netlinker_sock *s, netlinker_fn *fn, void *arg,
				      struct netlinker_error *e)
{
	return netlinker_exchange(s, nlmsg_hdr(s->io->msg), fn, arg, e, true);
}

/*
 * netlinker_message, netlinker_call, netlinker_request, netlinker_request_sized
 * and netlinker_drop serve user headers from netlinker-c 0.7.3 to 0.8.0: each
 * request has its own message, and asks for an ACK.
 */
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

static inline int netlinker_call(struct netlinker_sock *s, struct nl_msg *msg, netlinker_fn *fn,
				 void *arg, struct netlinker_error *e, bool sized)
{
	int err;

	memset(e, 0, sizeof(*e));

	if (!msg)
		return -ENOMEM;

	err = netlinker_open(s);

	if (err == 0) {
		nlmsg_hdr(msg)->nlmsg_flags |= NLM_F_ACK;

		err = netlinker_exchange(s, nlmsg_hdr(msg), fn, arg, e, sized);
	}

	nlmsg_free(msg);

	return err;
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
