#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>

#include <batch.h>

#define FAMILY 32

struct pair {
	struct netlinker_sock s;
	struct nl_sock *peer;
	struct nl_sock *stranger;
};

struct count {
	int replies;
	int stop;
};

static int each(const struct batch_nl_target *x, void *arg)
{
	struct count *c = arg;

	(void)x;

	c->replies++;

	return c->stop;
}

static struct nl_sock *connected(void)
{
	struct nl_sock *x = nl_socket_alloc();

	if (!x || nl_connect(x, NETLINK_USERSOCK) < 0) {
		fprintf(stderr, "no socket\n");
		exit(1);
	}

	return x;
}

static void pair_open(struct pair *p)
{
	p->s.sk = connected();
	p->s.io = NULL;
	p->peer = connected();
	p->stranger = connected();

	nl_socket_set_peer_port(p->s.sk, nl_socket_get_local_port(p->peer));

	if (netlinker_open(&p->s) < 0) {
		fprintf(stderr, "no buffers\n");
		exit(1);
	}
}

static void pair_close(struct pair *p)
{
	netlinker_close(&p->s);
	nl_socket_free(p->peer);
	nl_socket_free(p->stranger);
}

/* The header of the answer to the next request of the socket, as the kernel writes it. */
struct answer {
	struct nl_sock *from;
	uint16_t type;
	uint16_t flags;
	uint32_t seq;
	uint32_t port;
};

static struct answer answer(const struct pair *p, uint16_t type, uint16_t flags)
{
	struct answer x = { p->peer, type, flags, p->s.io->seq + 1,
			    nl_socket_get_local_port(p->s.sk) };

	return x;
}

static void send_answer(const struct pair *p, const struct answer *x, const void *body,
			size_t len)
{
	struct nl_msg *m = nlmsg_alloc_size(NLMSG_HDRLEN + len);
	struct nlmsghdr *h = m ? nlmsg_put(m, x->port, x->seq, x->type, (int)len, x->flags) : NULL;
	struct sockaddr_nl to;

	if (!h) {
		fprintf(stderr, "no message\n");
		exit(1);
	}

	memcpy(nlmsg_data(h), body, len);

	memset(&to, 0, sizeof(to));
	to.nl_family = AF_NETLINK;
	to.nl_pid = nl_socket_get_local_port(p->s.sk);

	if (sendto(nl_socket_get_fd(x->from), h, h->nlmsg_len, 0, (struct sockaddr *)&to,
		   sizeof(to)) != (ssize_t)h->nlmsg_len) {
		fprintf(stderr, "no send\n");
		exit(1);
	}

	nlmsg_free(m);
}

static void send_reply(const struct pair *p, const struct answer *x)
{
	struct {
		struct genlmsghdr g;
		struct nlattr a;
		uint32_t id;
	} body;

	memset(&body, 0, sizeof(body));
	body.g.cmd = BATCH_CMD_GET;
	body.g.version = BATCH_FAMILY_VERSION;
	body.a.nla_len = NLA_HDRLEN + sizeof(body.id);
	body.a.nla_type = BATCH_A_TARGET_ID;
	body.id = 7;

	send_answer(p, x, &body, sizeof(body));
}

static void send_done(const struct pair *p)
{
	struct answer x = answer(p, NLMSG_DONE, NLM_F_MULTI);
	int code = 0;

	send_answer(p, &x, &code, sizeof(code));
}

static void result(const char *name, int err, const struct netlinker_error *e,
		   const struct count *c, const struct netlinker_sock *s)
{
	printf("%s: %d, error: %d, replies: %d, socket %s\n", name, err, e->code, c->replies,
	       s->sk ? "open" : "closed");
}

static void get(const char *name, struct pair *p)
{
	static const struct batch_nl_get_do_req req;
	struct netlinker_error e;
	struct count c = { 0, 0 };
	int err = batch_nl_get_do(&p->s, FAMILY, &req, each, &c, &e);

	result(name, err, &e, &c, &p->s);
}

static void reply(void)
{
	struct pair p;
	struct answer x;

	pair_open(&p);
	x = answer(&p, FAMILY, 0);
	send_reply(&p, &x);
	get("reply", &p);
	pair_close(&p);
}


static void wrong_port(void)
{
	struct pair p;
	struct answer x;

	pair_open(&p);
	x = answer(&p, FAMILY, 0);
	x.port++;
	send_reply(&p, &x);
	get("wrong port", &p);
	pair_close(&p);
}

static void stranger(void)
{
	struct pair p;
	struct answer x;

	pair_open(&p);
	x = answer(&p, FAMILY, 0);
	x.from = p.stranger;
	send_reply(&p, &x);
	get("not the peer", &p);
	pair_close(&p);
}

static void overrun(void)
{
	struct pair p;
	struct answer x;

	pair_open(&p);
	x = answer(&p, NLMSG_OVERRUN, 0);
	send_answer(&p, &x, NULL, 0);
	get("overrun", &p);
	pair_close(&p);
}

static void short_error(void)
{
	struct pair p;
	struct answer x;
	int code = -EPERM;

	pair_open(&p);
	x = answer(&p, NLMSG_ERROR, 0);
	send_answer(&p, &x, &code, sizeof(code));
	get("short error", &p);
	pair_close(&p);
}

static void stopped(void)
{
	static const struct batch_nl_get_dump_req req;
	struct pair p;
	struct answer x;
	struct netlinker_error e;
	struct count c = { 0, 1 };
	int err;

	pair_open(&p);
	x = answer(&p, FAMILY, NLM_F_MULTI);
	send_reply(&p, &x);
	send_reply(&p, &x);
	send_done(&p);

	err = batch_nl_get_dump(&p.s, FAMILY, &req, each, &c, &e);
	result("stopped dump", err, &e, &c, &p.s);

	err = netlinker_family(&p.s, "nlctrl");
	printf("next request: %d, socket %s\n", err, p.s.sk ? "open" : "closed");

	pair_close(&p);
}

static void put(const char *name, struct pair *p)
{
	static const struct batch_nl_put_do_req req;
	struct netlinker_error e;
	struct count c = { 0, 0 };
	int err = batch_nl_put_do(&p->s, FAMILY, &req, &e);

	result(name, err, &e, &c, &p->s);
}

static void same(const struct pair *p, const struct nl_sock *sk)
{
	printf("same socket: %s\n", p->s.sk == sk ? "yes" : "no");
}

static void no_reply(void)
{
	struct pair p;
	struct nl_sock *sk;
	struct answer x;

	pair_open(&p);
	sk = p.s.sk;
	get("no reply", &p);

	x = answer(&p, FAMILY, 0);
	send_reply(&p, &x);
	get("next do", &p);
	same(&p, sk);

	pair_close(&p);
}

static void no_ack(void)
{
	struct pair p;
	struct nl_sock *sk;
	struct answer x;
	struct nlmsgerr ack;

	pair_open(&p);
	sk = p.s.sk;
	put("no ack", &p);

	memset(&ack, 0, sizeof(ack));
	x = answer(&p, NLMSG_ERROR, 0);
	send_answer(&p, &x, &ack, sizeof(ack));
	put("next do", &p);
	same(&p, sk);

	pair_close(&p);
}

/* A reply with the sequence number of an old request comes before the reply. */
static void wrong_seq(void)
{
	struct pair p;
	struct nl_sock *sk;
	struct answer x;
	struct answer stale;

	pair_open(&p);
	sk = p.s.sk;
	x = answer(&p, FAMILY, 0);
	stale = x;
	stale.seq = 9;
	send_reply(&p, &stale);
	send_reply(&p, &x);
	get("wrong sequence", &p);

	x = answer(&p, FAMILY, 0);
	send_reply(&p, &x);
	get("next do", &p);
	same(&p, sk);

	pair_close(&p);
}

static void wrong_seq_alone(void)
{
	struct pair p;
	struct answer x;

	pair_open(&p);
	x = answer(&p, FAMILY, 0);
	x.seq = 9;
	send_reply(&p, &x);
	get("wrong sequence alone", &p);
	pair_close(&p);
}

static void wrong_seq_dump(void)
{
	static const struct batch_nl_get_dump_req req;
	struct pair p;
	struct answer x;
	struct answer stale;
	struct netlinker_error e;
	struct count c = { 0, 0 };
	int err;

	pair_open(&p);
	x = answer(&p, FAMILY, NLM_F_MULTI);
	stale = x;
	stale.seq = 9;
	send_reply(&p, &x);
	send_reply(&p, &stale);
	send_reply(&p, &x);
	send_done(&p);

	err = batch_nl_get_dump(&p.s, FAMILY, &req, each, &c, &e);
	result("wrong sequence in a dump", err, &e, &c, &p.s);

	x = answer(&p, FAMILY, 0);
	send_reply(&p, &x);
	get("next do", &p);

	pair_close(&p);
}

static const struct {
	const char *name;
	void (*run)(void);
} cases[] = {
	{ "reply", reply },	    { "wrong-seq", wrong_seq },	    { "wrong-port", wrong_port },
	{ "stranger", stranger },   { "overrun", overrun },	    { "short-error", short_error },
	{ "stopped", stopped },	    { "no-reply", no_reply },	    { "no-ack", no_ack },
	{ "wrong-seq-alone", wrong_seq_alone }, { "wrong-seq-dump", wrong_seq_dump },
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
