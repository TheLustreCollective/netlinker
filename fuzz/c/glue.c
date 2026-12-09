/* SPDX-License-Identifier: MIT */

#include <inttypes.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>

#include <reader_nl_user.h>
#include <stock_nl_user.h>

struct fuzz_bytes {
	const void *data;
	size_t len;
};

struct fuzz_out {
	uint8_t *at;
	size_t cap;
};

struct text {
	char *at;
	size_t len;
	size_t cap;
};

static void put(struct text *o, const char *x)
{
	size_t n = strlen(x);

	if (o->len + n < o->cap)
		memcpy(o->at + o->len, x, n);

	o->len += n;
}

static void number(struct text *o, const char *fmt, ...) __attribute__((format(printf, 2, 3)));

static void number(struct text *o, const char *fmt, ...)
{
	char x[32];
	va_list args;

	va_start(args, fmt);
	vsnprintf(x, sizeof(x), fmt, args);
	va_end(args);

	put(o, x);
}

static void hex(struct text *o, const char *mark, const void *data, size_t len)
{
	const unsigned char *x = data;

	put(o, mark);

	for (size_t i = 0; i < len; i++)
		number(o, "%02x", x[i]);
}

#define NAME(f) put(o, #f "=")
#define END put(o, ";")
#define U(f)                                                   \
	if (x->present.f) {                                    \
		NAME(f);                                       \
		number(o, "%" PRIu64, (uint64_t)x->f);         \
		END;                                           \
	}
#define I(f)                                                   \
	if (x->present.f) {                                    \
		NAME(f);                                       \
		number(o, "%" PRId64, (int64_t)x->f);          \
		END;                                           \
	}
#define F(f)                                                   \
	if (x->present.f)                                      \
		put(o, #f "=1;");
#define S(f)                                                   \
	if (x->present.f) {                                    \
		NAME(f);                                       \
		hex(o, "s", x->f, strlen(x->f));               \
		END;                                           \
	}
#define B(f)                                                   \
	if (x->present.f) {                                    \
		NAME(f);                                       \
		hex(o, "b", x->f.data, x->f.len);              \
		END;                                           \
	}
#define N(f, set)                                              \
	if (x->present.f && nest_##set(o, #f, x->f) < 0)       \
		return -1;
#define LU(set, f)                                                             \
	if (x->present.f) {                                                    \
		struct netlinker_cursor c = x->f;                              \
		uint32_t v;                                                    \
		int r;                                                         \
		while ((r = stock_nl_##set##_##f##_next(&c, &v)) > 0) {        \
			NAME(f);                                               \
			number(o, "%" PRIu32, v);                              \
			END;                                                   \
		}                                                              \
		if (r < 0)                                                     \
			return -1;                                             \
	}
#define LS(set, f)                                                             \
	if (x->present.f) {                                                    \
		struct netlinker_cursor c = x->f;                              \
		const char *v;                                                 \
		int r;                                                         \
		while ((r = stock_nl_##set##_##f##_next(&c, &v)) > 0) {        \
			NAME(f);                                               \
			hex(o, "s", v, strlen(v));                             \
			END;                                                   \
		}                                                              \
		if (r < 0)                                                     \
			return -1;                                             \
	}
#define LN(set, f, inner)                                                      \
	if (x->present.f) {                                                    \
		struct netlinker_cursor c = x->f;                              \
		const struct nlattr *v;                                        \
		int r;                                                         \
		while ((r = stock_nl_##set##_##f##_next(&c, &v)) > 0)          \
			if (nest_##inner(o, #f, v) < 0)                        \
				return -1;                                     \
		if (r < 0)                                                     \
			return -1;                                             \
	}
#define NEST(set)                                                                      \
	static int nest_##set(struct text *o, const char *name, const struct nlattr *a) \
	{                                                                              \
		struct stock_nl_##set y;                                               \
		put(o, name);                                                          \
		put(o, "={");                                                          \
		if (stock_nl_##set##_parse_nest(a, &y) < 0 || set(o, &y) < 0)          \
			return -1;                                                     \
		put(o, "};");                                                          \
		return 0;                                                              \
	}

static int owner(struct text *o, const struct stock_nl_owner *x)
{
	U(uid) S(alias)

	return 0;
}

static int wire(struct text *o, const struct stock_nl_wire *x)
{
	U(port)

	return 0;
}

NEST(wire)

static int route(struct text *o, const struct stock_nl_route *x)
{
	N(wire, wire) U(hops)

	return 0;
}

static int bin(struct text *o, const struct stock_nl_bin *x)
{
	U(id)

	return 0;
}

NEST(bin)

static int shelf(struct text *o, const struct stock_nl_shelf *x)
{
	U(row) LU(shelf, slot) LN(shelf, bin, bin)

	return 0;
}

static int counter(struct text *o, const struct stock_nl_counter *x)
{
	S(name) U(unit) U(count) U(limit) B(mark)

	return 0;
}

NEST(owner)
NEST(route)
NEST(shelf)
NEST(counter)

static int item(struct text *o, const struct stock_nl_item *x)
{
	U(small) U(half) U(id) U(size) I(delta) I(shift) I(offset) I(balance) U(count) I(change)
	U(state) F(live) S(name) B(blob) U(port) U(addr) N(owner, owner) S(note) U(weight)
	B(extra) N(parent, owner) N(route, route) LU(item, tag) LS(item, label)
	LN(item, shelf, shelf) LN(item, counter, counter)

	return 0;
}

long fuzz_stock_text(struct fuzz_bytes message, struct fuzz_out out)
{
	struct text o = { (char *)out.at, 0, out.cap };
	struct stock_nl_item x;

	if (stock_nl_item_parse(message.data, &x) < 0 || item(&o, &x) < 0)
		return -1;

	return o.len < out.cap ? (long)o.len : -2;
}

struct fuzz_link {
	uint32_t id;
	struct fuzz_bytes key;
	struct fuzz_bytes salt;
	struct fuzz_bytes data;
	uint32_t peer;
};

struct fuzz_set {
	bool flag;
	uint8_t mode;
	uint16_t u16;
	uint32_t id;
	uint64_t u64;
	int8_t s8;
	int16_t s16;
	int32_t s32;
	int64_t s64;
	uint64_t uint;
	int64_t sint;
	uint16_t port;
	uint32_t addr;
	const char *name;
	const char *label;
	struct fuzz_bytes blob;
	struct fuzz_bytes raw;
	uint32_t mask;
	struct fuzz_link link;
	const struct fuzz_link *links;
	size_t nlinks;
	const uint32_t *tags;
	size_t ntags;
};

struct fuzz_request {
	uint8_t kind;
	struct fuzz_set set;
};

struct fuzz_put {
	size_t size;
	long len;
};

struct link_req {
	struct reader_nl_link_req link;
	struct reader_nl_peer_req peer;
};

static struct netlinker_binary binary(struct fuzz_bytes x)
{
	return (struct netlinker_binary){ x.data, x.len };
}

static void link_req(struct link_req *y, const struct fuzz_link *x)
{
	memset(y, 0, sizeof(*y));

	y->peer.present.id = 1;
	y->peer.id = x->peer;

	y->link.present.id = 1;
	y->link.present.key = 1;
	y->link.present.salt = 1;
	y->link.present.data = 1;
	y->link.present.peer = 1;
	y->link.id = x->id;
	y->link.key = binary(x->key);
	y->link.salt = binary(x->salt);
	y->link.data = binary(x->data);
	y->link.peer = &y->peer;
}

static struct reader_nl_link_req *links_req(const struct fuzz_set *x, struct link_req **keep)
{
	struct reader_nl_link_req *ys = calloc(x->nlinks + 1, sizeof(*ys));

	*keep = calloc(x->nlinks + 1, sizeof(**keep));

	for (size_t i = 0; ys && *keep && i < x->nlinks; i++) {
		link_req(&(*keep)[i], &x->links[i]);

		ys[i] = (*keep)[i].link;
		ys[i].peer = &(*keep)[i].peer;
	}

	return ys;
}

static void set_req(struct reader_nl_set_do_req *y, const struct fuzz_set *x,
		    const struct reader_nl_link_req *link, const struct reader_nl_link_req *links)
{
	memset(y, 0, sizeof(*y));

#define SET(f)                    \
	y->present.f = 1;         \
	y->f = x->f;
	SET(mode) SET(u16) SET(id) SET(u64) SET(s8) SET(s16) SET(s32) SET(s64) SET(uint)
	SET(sint) SET(port) SET(addr) SET(name) SET(label) SET(mask)
#undef SET

	y->present.flag = x->flag;
	y->present.blob = 1;
	y->blob = binary(x->blob);
	y->present.raw = 1;
	y->raw = binary(x->raw);
	y->present.link = 1;
	y->link = link;
	y->present.links = 1;
	y->links.items = links;
	y->links.count = x->nlinks;
	y->present.tags = 1;
	y->tags.items = x->tags;
	y->tags.count = x->ntags;
}

static int body(struct nl_msg *m, const struct fuzz_request *x, size_t *size)
{
	struct link_req one;
	struct link_req *keep = NULL;
	struct reader_nl_link_req *links = NULL;
	int err = 0;

	link_req(&one, &x->set.link);

	switch (x->kind) {
	case 0: {
		struct reader_nl_get_do_req y = { .present = { .id = 1, .link = 1 } };

		y.id = x->set.id;
		y.link = &one.link;
		*size = reader_nl_get_do_size(&y);
		err = netlinker_fits(*size) ? reader_nl_get_do_put(m, &y) : -E2BIG;
		break;
	}
	case 2: {
		struct reader_nl_set_do_req y;

		links = links_req(&x->set, &keep);

		if (!links || !keep) {
			err = -ENOMEM;
			break;
		}

		set_req(&y, &x->set, &one.link, links);
		*size = reader_nl_set_do_size(&y);
		err = netlinker_fits(*size) ? reader_nl_set_do_put(m, &y) : -E2BIG;
		break;
	}
	case 1: {
		struct reader_nl_get_dump_req y = { .present = { .name = 1 } };

		y.name = x->set.name;
		*size = reader_nl_get_dump_size(&y);
		err = netlinker_fits(*size) ? reader_nl_get_dump_put(m, &y) : -E2BIG;
		break;
	}
	default:
		*size = 0;
		break;
	}

	free(links);
	free(keep);

	return err;
}

struct fuzz_put fuzz_reader_put(const struct fuzz_request *x, struct fuzz_out out)
{
	struct fuzz_put r = { 0, -1 };
	struct nl_msg *m = nlmsg_alloc_size(NETLINKER_REQUEST);
	struct nlmsghdr *h;
	int err;

	if (!m || !genlmsg_put(m, NL_AUTO_PORT, NL_AUTO_SEQ, 0x20, 0, 0, 1, 1)) {
		nlmsg_free(m);

		return r;
	}

	err = body(m, x, &r.size);
	h = nlmsg_hdr(m);
	r.len = err == -E2BIG ? -2 : err < 0 ? -1 : nlmsg_attrlen(h, GENL_HDRLEN);

	if (r.len >= 0 && (size_t)r.len <= out.cap)
		memcpy(out.at, nlmsg_attrdata(h, GENL_HDRLEN), (size_t)r.len);

	nlmsg_free(m);

	return r;
}
