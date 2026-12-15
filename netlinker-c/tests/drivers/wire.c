#include <inttypes.h>
#include <stdio.h>

#include <reader.h>
#include <watch.h>

#include "cases.h"

static const char *error(int err)
{
	static char text[16];

	if (err == -EPROTO)
		return "EPROTO";

	if (err == -EMSGSIZE)
		return "EMSGSIZE";

	snprintf(text, sizeof(text), "%d", err);

	return text;
}

static void bytes(const char *indent, const char *name, struct netlinker_binary x)
{
	const unsigned char *b = x.data;

	printf("%s%s:", indent, name);

	for (size_t i = 0; i < x.len; i++)
		printf(" %02x", b[i]);

	printf("\n");
}

static void peer(const struct nlattr *n)
{
	struct reader_nl_peer x;
	int err = reader_nl_peer_parse_nest(n, &x);

	if (err < 0)
		printf("    peer: %s\n", error(err));
	else if (x.present.id)
		printf("    peer id: %" PRIu32 "\n", x.id);
}

static void nested_link(const char *name, const struct nlattr *n)
{
	struct reader_nl_link x;
	int err = reader_nl_link_parse_nest(n, &x);

	if (err < 0) {
		printf("  %s: %s\n", name, error(err));

		return;
	}

	printf("  %s:\n", name);

	if (x.present.id)
		printf("    id: %" PRIu32 "\n", x.id);

	if (x.present.key)
		bytes("    ", "key", x.key);

	if (x.present.salt)
		bytes("    ", "salt", x.salt);

	if (x.present.data)
		bytes("    ", "data", x.data);

	if (x.present.peer)
		peer(x.peer);
}

static void cursors(const struct reader_nl_item *x)
{
	struct netlinker_cursor c = x->links;
	const struct nlattr *n;
	uint32_t tag;

	while (x->present.links && reader_nl_item_links_next(&c, &n) > 0)
		nested_link("links", n);

	c = x->tags;

	while (x->present.tags && reader_nl_item_tags_next(&c, &tag) > 0)
		printf("  tags: %" PRIu32 "\n", tag);
}

static void item(const struct reader_nl_item *x)
{
	if (x->present.flag)
		printf("  flag\n");

	if (x->present.mode)
		printf("  mode: %u\n", (unsigned int)x->mode);

	if (x->present.u16)
		printf("  u16: %u\n", (unsigned int)x->u16);

	if (x->present.id)
		printf("  id: %" PRIu32 "\n", x->id);

	if (x->present.u64)
		printf("  u64: %" PRIu64 "\n", x->u64);

	if (x->present.s8)
		printf("  s8: %d\n", (int)x->s8);

	if (x->present.s16)
		printf("  s16: %d\n", (int)x->s16);

	if (x->present.s32)
		printf("  s32: %" PRId32 "\n", x->s32);

	if (x->present.s64)
		printf("  s64: %" PRId64 "\n", x->s64);

	if (x->present.uint)
		printf("  uint: %" PRIu64 "\n", x->uint);

	if (x->present.sint)
		printf("  sint: %" PRId64 "\n", x->sint);

	if (x->present.port)
		printf("  port: %u\n", (unsigned int)x->port);

	if (x->present.addr)
		printf("  addr: %08" PRIx32 "\n", x->addr);

	if (x->present.name)
		printf("  name: \"%s\"\n", x->name);

	if (x->present.label)
		printf("  label: \"%s\"\n", x->label);

	if (x->present.blob)
		bytes("  ", "blob", x->blob);

	if (x->present.raw)
		bytes("  ", "raw", x->raw);

	if (x->present.mask)
		printf("  mask: %" PRIx32 "\n", x->mask);

	if (x->present.link)
		nested_link("link", x->link);

	cursors(x);

	if (x->present.opaque)
		printf("  opaque: %d bytes\n", nla_len(x->opaque));
}

static void parse(const char *name, const struct nlmsghdr *h)
{
	struct reader_nl_item x;
	int err = reader_nl_item_parse(h, &x);

	if (err < 0) {
		printf("%s: %s\n", name, error(err));

		return;
	}

	printf("%s:\n", name);
	item(&x);
}

static struct nl_msg *message(size_t size)
{
	struct nl_msg *m = nlmsg_alloc_size(NLMSG_HDRLEN + GENL_HDRLEN + size);

	if (m && !genlmsg_put(m, NL_AUTO_PORT, NL_AUTO_SEQ, 32, 0, 0, READER_CMD_SET,
			      READER_FAMILY_VERSION)) {
		nlmsg_free(m);

		return NULL;
	}

	return m;
}

static int put(struct nl_msg *m, const struct reader_nl_set_do_req *req)
{
	return m ? reader_nl_set_do_put(m, req) : -ENOMEM;
}

static void round_trip(void)
{
	static const unsigned char key[] = { 1, 2, 3, 4, 5, 6 };
	static const unsigned char salt[] = { 7, 8 };
	static const uint32_t tags[] = { 7, 8, 9 };
	static unsigned char large[8192];
	struct reader_nl_peer_req p;
	struct reader_nl_link_req links[2];
	struct reader_nl_set_do_req req;
	struct nl_msg *m;
	int err;

	memset(&p, 0, sizeof(p));
	memset(links, 0, sizeof(links));
	memset(&req, 0, sizeof(req));

	p.present.id = 1;
	p.id = 9;

	links[0].present.id = 1;
	links[0].id = 2;
	links[0].present.key = 1;
	links[0].key.data = key;
	links[0].key.len = sizeof(key);
	links[0].present.salt = 1;
	links[0].salt.data = salt;
	links[0].salt.len = sizeof(salt);
	links[0].present.peer = 1;
	links[0].peer = &p;
	links[1].present.id = 1;
	links[1].id = 3;

	req.present.flag = 1;
	req.present.mode = 1;
	req.mode = 1;
	req.present.u16 = 1;
	req.u16 = 65535;
	req.present.id = 1;
	req.id = 4000000000U;
	req.present.u64 = 1;
	req.u64 = UINT64_MAX;
	req.present.s8 = 1;
	req.s8 = INT8_MIN;
	req.present.s16 = 1;
	req.s16 = -5;
	req.present.s32 = 1;
	req.s32 = INT32_MIN;
	req.present.s64 = 1;
	req.s64 = INT64_MIN;
	req.present.uint = 1;
	req.uint = 100;
	req.present.sint = 1;
	req.sint = -1;
	req.present.port = 1;
	req.port = 443;
	req.present.addr = 1;
	req.addr = 0x7f000001U;
	req.present.name = 1;
	req.name = "a name";
	req.present.label = 1;
	req.label = "";
	req.present.blob = 1;
	req.blob.data = key;
	req.blob.len = sizeof(key);
	req.present.raw = 1;
	req.raw.data = salt;
	req.raw.len = 0;
	req.present.mask = 1;
	req.mask = 3;
	req.present.link = 1;
	req.link = &links[1];
	req.present.links = 1;
	req.links.items = links;
	req.links.count = 2;
	req.present.tags = 1;
	req.tags.items = tags;
	req.tags.count = 3;

	m = message(reader_nl_set_do_size(&req));
	err = put(m, &req);

	if (err < 0)
		printf("round trip: put %s\n", error(err));
	else
		parse("round trip", nlmsg_hdr(m));

	nlmsg_free(m);

	m = message(0);
	memset(&req, 0, sizeof(req));
	req.present.raw = 1;
	req.raw.data = large;
	req.raw.len = sizeof(large);

	printf("a value larger than the message: %s\n", error(put(m, &req)));

	nlmsg_free(m);
}

static int record(const struct watch_nl_item *x, void *arg)
{
	unsigned int *count = arg;

	*count += 1;

	if (x->present.id)
		printf("  record id: %" PRIu32 "\n", x->id);

	return 0;
}

static int walk(const struct wire *w, int (*each)(struct nlmsghdr *, void *), void *arg)
{
	static uint32_t buffer[1024];
	struct nlmsghdr *h = (struct nlmsghdr *)(void *)buffer;
	int rest = (int)w->len;
	int err = 0;

	memcpy(buffer, w->data, w->len);

	while (err >= 0 && nlmsg_ok(h, rest)) {
		err = each(h, arg);
		h = nlmsg_next(h, &rest);
	}

	return err;
}

static void end(int err, unsigned int count)
{
	if (err < 0)
		printf("  %s\n", error(err));
	else
		printf("  records: %u\n", count);
}

static void events(void)
{
	for (size_t i = 0; i < sizeof(get_cases) / sizeof(get_cases[0]); i++) {
		unsigned int count = 0;
		struct watch_nl_get_call call = { record, &count };
		int err;

		printf("%s:\n", get_cases[i].name);
		err = walk(&get_cases[i], watch_nl_get_each, &call);
		end(err, count);
	}

	for (size_t i = 0; i < sizeof(scan_cases) / sizeof(scan_cases[0]); i++) {
		int err;

		printf("%s:\n", scan_cases[i].name);
		err = walk(&scan_cases[i], watch_nl_event, NULL);
		end(err, 0);
	}
}

int main(void)
{
	static uint32_t buffer[1024];

	for (size_t i = 0; i < sizeof(cases) / sizeof(cases[0]); i++) {
		memcpy(buffer, cases[i].data, cases[i].len);
		parse(cases[i].name, (const struct nlmsghdr *)(const void *)buffer);
	}

	round_trip();
	events();

	return 0;
}
