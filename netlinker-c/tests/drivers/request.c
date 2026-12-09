#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>

#include <batch.h>

#define FAMILY 32
#define WIDE 2000
#define LONG 500
#define SMALL 3

struct pair {
	struct netlinker_sock s;
	struct nl_sock *peer;
};

static unsigned char seen[65536];

static int each(const struct batch_nl_target *x, void *arg)
{
	(void)x;
	(void)arg;

	return 0;
}

static void pair_open(struct pair *p)
{
	p->s.sk = nl_socket_alloc();
	p->s.io = NULL;
	p->peer = nl_socket_alloc();

	if (!p->s.sk || !p->peer || nl_connect(p->s.sk, NETLINK_USERSOCK) < 0 ||
	    nl_connect(p->peer, NETLINK_USERSOCK) < 0) {
		fprintf(stderr, "no socket pair\n");
		exit(1);
	}

	nl_socket_set_peer_port(p->s.sk, nl_socket_get_local_port(p->peer));

	if (netlinker_open(&p->s) < 0) {
		fprintf(stderr, "no buffers\n");
		exit(1);
	}
}

/* The peer answers the next request of the socket, as the kernel does. */
static uint32_t port(const struct pair *p)
{
	return nl_socket_get_local_port(p->s.sk);
}

static uint32_t next(const struct pair *p)
{
	return p->s.io->seq + 1;
}

static void pair_close(struct pair *p)
{
	netlinker_close(&p->s);
	nl_socket_free(p->peer);
}

static void send_message(struct pair *p, struct nl_msg *m)
{
	struct sockaddr_nl to;

	if (!m) {
		fprintf(stderr, "no message\n");
		exit(1);
	}

	memset(&to, 0, sizeof(to));
	to.nl_family = AF_NETLINK;
	to.nl_pid = nl_socket_get_local_port(p->s.sk);

	if (sendto(nl_socket_get_fd(p->peer), nlmsg_hdr(m), nlmsg_hdr(m)->nlmsg_len, 0,
		   (struct sockaddr *)&to, sizeof(to)) != (ssize_t)nlmsg_hdr(m)->nlmsg_len) {
		fprintf(stderr, "no send\n");
		exit(1);
	}

	nlmsg_free(m);
}

static void send_ack(struct pair *p)
{
	struct nl_msg *m = nlmsg_alloc();
	struct nlmsghdr *h = m ? nlmsg_put(m, port(p), next(p), NLMSG_ERROR,
				     sizeof(struct nlmsgerr), NLM_F_CAPPED)
			       : NULL;

	if (h)
		memset(nlmsg_data(h), 0, sizeof(struct nlmsgerr));

	send_message(p, h ? m : NULL);
}

static void send_done(struct pair *p, int code, int flags)
{
	struct nl_msg *m = nlmsg_alloc();
	struct nlmsghdr *h =
		m ? nlmsg_put(m, port(p), next(p), NLMSG_DONE, sizeof(code), NLM_F_MULTI | flags) : NULL;

	if (h)
		memcpy(nlmsg_data(h), &code, sizeof(code));

	send_message(p, h ? m : NULL);
}

static ssize_t receive(struct pair *p)
{
	return recv(nl_socket_get_fd(p->peer), seen, sizeof(seen), MSG_DONTWAIT);
}

static void count(struct pair *p)
{
	ssize_t n = receive(p);
	struct nlmsghdr *h = (struct nlmsghdr *)seen;
	const struct nlattr *a;
	int rest;
	int names = 0;
	size_t bytes = 0;

	if (n >= (ssize_t)NLMSG_HDRLEN && nlmsg_ok(h, (int)n) && nlmsg_datalen(h) >= (int)GENL_HDRLEN)
		for (a = nlmsg_attrdata(h, GENL_HDRLEN), rest = nlmsg_attrlen(h, GENL_HDRLEN);
		     nla_ok(a, rest); a = nla_next(a, &rest))
			if (nla_type(a) == BATCH_A_TARGET_NAME) {
				names++;
				bytes += (size_t)nla_len(a);
			}

	printf("names: %d, bytes: %zu\n", names, bytes);
}

static void show(struct pair *p)
{
	ssize_t n = receive(p);
	struct nlmsghdr *h = (struct nlmsghdr *)seen;

	if (n >= (ssize_t)NLMSG_HDRLEN) {
		h->nlmsg_seq = 0;
		h->nlmsg_pid = 0;
	}

	for (ssize_t i = 0; i < n; i++)
		printf("%02x", seen[i]);

	printf("\n");
}

static const char *const *names(size_t n)
{
	static char text[WIDE][24];
	static const char *list[WIDE];

	for (size_t i = 0; i < n && i < WIDE; i++) {
		snprintf(text[i], sizeof(text[i]), "target-%013zu", i);
		list[i] = text[i];
	}

	return list;
}

static void get_do(struct pair *p, size_t n)
{
	struct batch_nl_get_do_req req = { { 1 }, { names(n), n } };
	struct netlinker_error e;
	int err = batch_nl_get_do(&p->s, FAMILY, &req, each, NULL, &e);

	printf("do: %d, error: %d\n", err, e.code);
}

static void do_long(void)
{
	struct pair p;

	pair_open(&p);
	send_ack(&p);
	get_do(&p, LONG);
	count(&p);
	pair_close(&p);
}

static void dump_long(void)
{
	struct pair p;
	struct batch_nl_get_dump_req req = { { 1 }, { names(LONG), LONG } };
	struct netlinker_error e;
	int err;

	pair_open(&p);
	send_done(&p, 0, 0);

	err = batch_nl_get_dump(&p.s, FAMILY, &req, each, NULL, &e);
	printf("dump: %d, error: %d\n", err, e.code);

	count(&p);
	pair_close(&p);
}

static void dump_end(int code, int flags)
{
	struct pair p;
	struct batch_nl_get_dump_req req = { { 1 }, { names(SMALL), SMALL } };
	struct netlinker_error e;
	int err;

	pair_open(&p);
	send_done(&p, code, flags);

	err = batch_nl_get_dump(&p.s, FAMILY, &req, each, NULL, &e);
	printf("dump: %d, error: %d, interrupted: %d\n", err, e.code, e.interrupted);

	pair_close(&p);
}

static void dump_clean(void)
{
	dump_end(0, 0);
}

static void dump_interrupted(void)
{
	dump_end(0, NLM_F_DUMP_INTR);
}

static void dump_interrupted_error(void)
{
	dump_end(-EINVAL, NLM_F_DUMP_INTR);
}

static void too_wide(void)
{
	struct pair p;

	pair_open(&p);
	get_do(&p, WIDE);
	send_ack(&p);
	get_do(&p, LONG);
	count(&p);
	pair_close(&p);
}

static void small(void)
{
	struct pair p;

	pair_open(&p);
	send_ack(&p);
	get_do(&p, SMALL);
	show(&p);
	pair_close(&p);
}

static void measure(const char *kind, const struct batch_nl_put_do_req *req)
{
	struct nl_msg *m = nlmsg_alloc();
	uint32_t before = m ? nlmsg_hdr(m)->nlmsg_len : 0;

	if (!m || batch_nl_put_do_put(m, req) < 0) {
		fprintf(stderr, "no put\n");
		exit(1);
	}

	printf("%s: %zu %" PRIu32 "\n", kind, batch_nl_put_do_size(req),
	       nlmsg_hdr(m)->nlmsg_len - before);

	nlmsg_free(m);
}

static void sizes(void)
{
	static const unsigned char blob[] = { 1, 2, 3, 4, 5 };
	static const uint32_t tags[] = { 7, 8, 9 };
	static const struct batch_nl_inner_req inner = { { 1 }, 6 };
	static const struct batch_nl_inner_req inners[] = { { { 1 }, 1 }, { { 0 }, 0 } };
	struct batch_nl_put_do_req each = {
		.present = { 1, 1, 1, 1, 1, 1, 1, 1, 1, 1 },
		.name = { names(2), 2 },
		.id = 4,
		.port = 443,
		.addr = 0x7f000001U,
		.label = "a label",
		.blob = { blob, sizeof(blob) },
		.inner = &inner,
		.tags = { tags, 3 },
		.inners = { inners, 2 },
	};
	const struct {
		const char *kind;
		struct batch_nl_put_do_req req;
	} one[] = {
		{ "fixed", { .present.id = 1, .id = each.id } },
		{ "be16", { .present.port = 1, .port = each.port } },
		{ "be32", { .present.addr = 1, .addr = each.addr } },
		{ "flag", { .present.flag = 1 } },
		{ "string", { .present.label = 1, .label = each.label } },
		{ "binary", { .present.blob = 1, .blob = each.blob } },
		{ "nest", { .present.inner = 1, .inner = each.inner } },
		{ "multi string", { .present.name = 1, .name = { each.name.items, each.name.count } } },
		{ "multi scalar", { .present.tags = 1, .tags = { each.tags.items, each.tags.count } } },
		{ "multi nest", { .present.inners = 1, .inners = { each.inners.items, each.inners.count } } },
	};

	for (size_t i = 0; i < sizeof(one) / sizeof(one[0]); i++)
		measure(one[i].kind, &one[i].req);

	measure("each", &each);
}

static void put_blob(size_t len)
{
	static unsigned char blob[NETLINKER_REQUEST];
	struct pair p;
	struct batch_nl_put_do_req req = { .present.blob = 1, .blob = { blob, len } };
	struct netlinker_error e;
	int err;

	pair_open(&p);
	send_ack(&p);

	err = batch_nl_put_do(&p.s, FAMILY, &req, &e);
	printf("do: %d, error: %d\n", err, e.code);
	printf("sent: %zd\n", receive(&p));

	pair_close(&p);
}

static void at_bound(void)
{
	put_blob(NETLINKER_REQUEST - NLMSG_HDRLEN - GENL_HDRLEN - NLA_HDRLEN);
}

static void above_bound(void)
{
	put_blob(NETLINKER_REQUEST - NLMSG_HDRLEN - GENL_HDRLEN - NLA_HDRLEN + NLA_ALIGNTO);
}

static void put_wide(const char *what, const struct batch_nl_put_do_req *req)
{
	struct pair p;
	struct netlinker_error e;
	int err;

	pair_open(&p);
	send_ack(&p);

	err = batch_nl_put_do(&p.s, FAMILY, req, &e);
	printf("%s: size above the bound: %d, do: %d, error: %d, sent: %zd\n", what,
	       batch_nl_put_do_size(req) > NETLINKER_REQUEST, err, e.code, receive(&p));

	pair_close(&p);
}

static void put_show(const struct batch_nl_put_do_req *req)
{
	struct pair p;
	struct netlinker_error e;
	int err;

	pair_open(&p);
	send_ack(&p);

	err = batch_nl_put_do(&p.s, FAMILY, req, &e);
	printf("do: %d, error: %d\n", err, e.code);

	show(&p);
	pair_close(&p);
}

static void put_each(void)
{
	static const unsigned char blob[] = { 1, 2, 3, 4, 5 };
	static const uint32_t tags[] = { 7, 8, 9 };
	static const struct batch_nl_inner_req inner = { { 1 }, 6 };
	static const struct batch_nl_inner_req inners[] = { { { 1 }, 1 }, { { 1 }, 2 } };
	const struct batch_nl_put_do_req req = {
		.present = { 1, 1, 1, 1, 1, 1, 1, 1, 1, 1 },
		.name = { names(2), 2 },
		.id = 4,
		.port = 443,
		.addr = 0x7f000001U,
		.label = "a label",
		.blob = { blob, sizeof(blob) },
		.inner = &inner,
		.tags = { tags, 3 },
		.inners = { inners, 2 },
	};

	put_show(&req);
}

static void empty_nest(void)
{
	static const struct batch_nl_inner_req empty;
	const struct batch_nl_put_do_req req = { .present.inner = 1, .inner = &empty };

	put_show(&req);
}

static void empty_multi_nest(void)
{
	static const struct batch_nl_inner_req empty;
	const struct batch_nl_put_do_req req = { .present.inners = 1, .inners = { &empty, 1 } };

	put_show(&req);
}

static void wrap(void)
{
	static const unsigned char blob[1];
	static const uint32_t tags[1];
	const struct batch_nl_put_do_req length = { .present.blob = 1,
						    .blob = { blob, SIZE_MAX - 2 } };
	const struct batch_nl_put_do_req count = { .present.tags = 1,
						   .tags = { tags, SIZE_MAX / 8 + 1 } };

	put_wide("length", &length);
	put_wide("count", &count);
}

static const struct {
	const char *name;
	void (*run)(void);
} cases[] = {
	{ "do-long", do_long },
	{ "dump-long", dump_long },
	{ "dump-clean", dump_clean },
	{ "dump-interrupted", dump_interrupted },
	{ "dump-interrupted-error", dump_interrupted_error },
	{ "too-wide", too_wide },
	{ "small", small },
	{ "sizes", sizes },
	{ "at-bound", at_bound },
	{ "above-bound", above_bound },
	{ "wrap", wrap },
	{ "empty-nest", empty_nest },
	{ "empty-multi-nest", empty_multi_nest },
	{ "put-each", put_each },
};

int main(int argc, char **argv)
{
	alarm(2);

	for (size_t i = 0; i < sizeof(cases) / sizeof(cases[0]); i++)
		if (argc == 2 && strcmp(argv[1], cases[i].name) == 0) {
			cases[i].run();

			return 0;
		}

	fprintf(stderr, "no case\n");

	return 1;
}
