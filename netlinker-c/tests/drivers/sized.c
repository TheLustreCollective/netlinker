#ifndef NETLINKER_BUFFER
#define NETLINKER_BUFFER 512
#endif

#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/wait.h>
#include <unistd.h>

#include <sized.h>

#define FAMILY 32
#define LARGE 1000
#define WIDE 60000

struct pair {
	struct netlinker_sock s;
	struct nl_sock *peer;
};

struct count {
	int records;
	size_t data;
};

static int each(const struct sized_nl_record *x, void *arg)
{
	struct count *c = arg;

	c->records++;
	c->data += x->present.data ? x->data.len : 0;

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

static void send_bytes(struct pair *p, const void *data, size_t len)
{
	struct sockaddr_nl to;

	memset(&to, 0, sizeof(to));
	to.nl_family = AF_NETLINK;
	to.nl_pid = nl_socket_get_local_port(p->s.sk);

	if (sendto(nl_socket_get_fd(p->peer), data, len, 0, (struct sockaddr *)&to, sizeof(to)) !=
	    (ssize_t)len) {
		fprintf(stderr, "no send of %zu bytes\n", len);
		exit(1);
	}
}

static void send_message(struct pair *p, struct nl_msg *m)
{
	if (!m) {
		fprintf(stderr, "no message\n");
		exit(1);
	}

	send_bytes(p, nlmsg_hdr(m), nlmsg_hdr(m)->nlmsg_len);
	nlmsg_free(m);
}

static void send_record(struct pair *p, uint32_t id, size_t len)
{
	static unsigned char data[WIDE];
	struct nl_msg *m =
		nlmsg_alloc_size(NLMSG_HDRLEN + GENL_HDRLEN + 2 * NLA_HDRLEN + sizeof(id) + len);

	if (m && (!genlmsg_put(m, port(p), next(p), FAMILY, 0, NLM_F_MULTI, SIZED_CMD_LIST, 1) ||
		  nla_put_u32(m, SIZED_A_RECORD_ID, id) < 0 ||
		  nla_put(m, SIZED_A_RECORD_DATA, (int)len, data) < 0)) {
		nlmsg_free(m);
		m = NULL;
	}

	send_message(p, m);
}

static void send_done(struct pair *p)
{
	struct nl_msg *m = nlmsg_alloc();
	struct nlmsghdr *h =
		m ? nlmsg_put(m, port(p), next(p), NLMSG_DONE, sizeof(int), NLM_F_MULTI) : NULL;

	if (h)
		memset(nlmsg_data(h), 0, sizeof(int));

	send_message(p, h ? m : NULL);
}

static void send_error(struct pair *p, int code)
{
	struct nl_msg *m = nlmsg_alloc();
	struct nlmsghdr *h = m ? nlmsg_put(m, port(p), next(p), NLMSG_ERROR,
				     sizeof(struct nlmsgerr), NLM_F_CAPPED)
			       : NULL;
	struct nlmsgerr *e = h ? nlmsg_data(h) : NULL;

	if (e) {
		memset(e, 0, sizeof(*e));
		e->error = code;
	}

	send_message(p, e ? m : NULL);
}

static void result(const char *name, int err, const struct count *c, const struct pair *p)
{
	printf("%s: %d, records: %d, data: %zu bytes, socket %s\n", name, err, c->records, c->data,
	       p->s.sk ? "open" : "closed");
}

typedef int dump_fn(struct netlinker_sock *s, int family, sized_nl_list_fn *fn, void *arg,
		    struct netlinker_error *e);

static void record(dump_fn *dump, size_t len)
{
	struct pair p;
	struct count c = { 0, 0 };
	struct netlinker_error e;
	int err;

	pair_open(&p);
	send_record(&p, 1, len);
	send_done(&p);

	err = dump(&p.s, FAMILY, each, &c, &e);
	result("dump", err, &c, &p);

	pair_close(&p);
}

static void sized_large(void)
{
	record(sized_nl_list_dump, LARGE);
}

static void fixed_large(void)
{
	record(sized_nl_scan_dump, LARGE);
}

static void fixed_wide(void)
{
	record(sized_nl_scan_dump, WIDE);
}

static void after_an_error(void)
{
	struct pair p;
	struct count c = { 0, 0 };
	struct netlinker_error e;
	int err;

	pair_open(&p);
	send_error(&p, -EPERM);

	err = sized_nl_list_do(&p.s, FAMILY, each, &c, &e);
	result("sized do", err, &c, &p);

	send_record(&p, 2, LARGE);
	send_done(&p);

	err = sized_nl_scan_dump(&p.s, FAMILY, each, &c, &e);
	result("fixed dump", err, &c, &p);

	pair_close(&p);
}

static void no_message(struct pair *p, dump_fn *dump)
{
	struct count c = { 0, 0 };
	struct netlinker_error e;
	int err;

	send_bytes(p, "\0\0\0", 4);
	send_record(p, 3, 8);
	send_done(p);

	err = dump(&p->s, FAMILY, each, &c, &e);
	result("dump", err, &c, p);
	printf("error: %d\n", e.code);
}

static void bounded(void (*run)(struct pair *p))
{
	pid_t child;
	int status;

	fflush(stdout);
	child = fork();

	if (child == 0) {
		struct pair p;

		dup2(STDOUT_FILENO, STDERR_FILENO);
		alarm(2);
		pair_open(&p);
		run(&p);
		pair_close(&p);
		exit(0);
	}

	if (child < 0 || waitpid(child, &status, 0) != child) {
		fprintf(stderr, "no child\n");
		exit(1);
	}

	if (WIFSIGNALED(status) && WTERMSIG(status) == SIGALRM)
		printf("dump: no end after 2 seconds\n");
	else if (!WIFEXITED(status) || WEXITSTATUS(status) != 0)
		printf("child status: %d\n", status);
}

static void sized_no_message(struct pair *p)
{
	no_message(p, sized_nl_list_dump);
}

static void fixed_no_message(struct pair *p)
{
	no_message(p, sized_nl_scan_dump);
}

static void reopen(struct pair *p)
{
	int family;

	no_message(p, sized_nl_list_dump);

	family = netlinker_family(&p->s, "nlctrl");
	printf("family: %d, socket %s\n", family, p->s.sk ? "open" : "closed");
}

static void sized_empty(void)
{
	bounded(sized_no_message);
}

static void fixed_empty(void)
{
	bounded(fixed_no_message);
}

static void after_empty(void)
{
	bounded(reopen);
}

static const struct {
	const char *name;
	void (*run)(void);
} cases[] = {
	{ "sized-large", sized_large },	      { "fixed-large", fixed_large },
	{ "after-an-error", after_an_error }, { "sized-empty", sized_empty },
	{ "fixed-empty", fixed_empty },	      { "after-empty", after_empty },
	{ "fixed-wide", fixed_wide },
};

int main(int argc, char **argv)
{
	for (size_t i = 0; i < sizeof(cases) / sizeof(cases[0]); i++)
		if (argc == 2 && strcmp(argv[1], cases[i].name) == 0) {
			cases[i].run();

			return 0;
		}

	fprintf(stderr, "no case\n");

	return 1;
}
