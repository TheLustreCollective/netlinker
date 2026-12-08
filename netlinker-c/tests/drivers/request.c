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

static int any_sequence(struct nl_msg *msg, void *arg)
{
	(void)msg;
	(void)arg;

	return NL_OK;
}

static void pair_open(struct pair *p)
{
	p->s.sk = nl_socket_alloc();
	p->s.cb = nl_cb_alloc(NL_CB_DEFAULT);
	p->peer = nl_socket_alloc();

	if (!p->s.sk || !p->s.cb || !p->peer || nl_connect(p->s.sk, NETLINK_USERSOCK) < 0 ||
	    nl_connect(p->peer, NETLINK_USERSOCK) < 0 ||
	    nl_socket_set_msg_buf_size(p->s.sk, NETLINKER_BUFFER) < 0 ||
	    nl_cb_set(p->s.cb, NL_CB_SEQ_CHECK, NL_CB_CUSTOM, any_sequence, NULL) < 0) {
		fprintf(stderr, "no socket pair\n");
		exit(1);
	}

	nl_socket_disable_msg_peek(p->s.sk);
	nl_socket_set_peer_port(p->s.sk, nl_socket_get_local_port(p->peer));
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
	struct nlmsghdr *h =
		m ? nlmsg_put(m, 0, 0, NLMSG_ERROR, sizeof(struct nlmsgerr), NLM_F_CAPPED) : NULL;

	if (h)
		memset(nlmsg_data(h), 0, sizeof(struct nlmsgerr));

	send_message(p, h ? m : NULL);
}

static void send_done(struct pair *p)
{
	struct nl_msg *m = nlmsg_alloc();
	struct nlmsghdr *h = m ? nlmsg_put(m, 0, 0, NLMSG_DONE, sizeof(int), NLM_F_MULTI) : NULL;

	if (h)
		memset(nlmsg_data(h), 0, sizeof(int));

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
	send_done(&p);

	err = batch_nl_get_dump(&p.s, FAMILY, &req, each, NULL, &e);
	printf("dump: %d, error: %d\n", err, e.code);

	count(&p);
	pair_close(&p);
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

static const struct {
	const char *name;
	void (*run)(void);
} cases[] = {
	{ "do-long", do_long },
	{ "dump-long", dump_long },
	{ "too-wide", too_wide },
	{ "small", small },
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
