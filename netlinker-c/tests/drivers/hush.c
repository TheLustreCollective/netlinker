#include <errno.h>
#include <inttypes.h>
#include <stdio.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/wait.h>
#include <unistd.h>

#include <hush.h>

#define UNKNOWN 99
#define ROW 1000
#define CALLERS 8
#define EACH 100

struct run {
	struct netlinker_sock *s;
	int family;
	struct netlinker_error *e;
};

static void address(uint32_t x)
{
	printf("%u.%u.%u.%u", x >> 24, x >> 16 & 0xff, x >> 8 & 0xff, x & 0xff);
}

static int keep(const struct hush_nl_hush *x, void *arg)
{
	*(struct hush_nl_hush *)arg = *x;

	return 0;
}

static int echo(const struct run *r, uint32_t id, struct hush_nl_hush *out)
{
	struct hush_nl_echo_do_req req = { { 1 }, id };

	return hush_nl_echo_do(r->s, r->family, &req, keep, out, r->e);
}

static int echoed(const struct run *r, const char *name, uint32_t id)
{
	struct hush_nl_hush x;
	int err = echo(r, id, &x);

	if (err == -EIO)
		printf("%s: refused\n", name);
	else if (err == 0)
		printf("%s: id %u\n", name, x.id);

	return err == -EIO ? 0 : err;
}

static int missing(const struct run *r)
{
	struct hush_nl_mute_do_req mute = { { 1 }, 5 };
	const struct nl_sock *sk = r->s->sk;
	int err = hush_nl_mute_do(r->s, r->family, &mute, NULL, NULL, r->e);

	printf("mute: %s\n", err == -ENOMSG ? "no reply" : "an answer");

	err = echoed(r, "echo", 6);

	printf("same socket: %s\n", r->s->sk == sk ? "yes" : "no");

	return err;
}

static int flags(const struct run *r)
{
	struct hush_nl_mark_do_req mark = { { 1 }, 1 };
	struct hush_nl_hush x;
	int err = echo(r, 1, &x);

	if (err < 0)
		return err;

	printf("echo: flags %#x\n", x.flags);

	err = hush_nl_mark_do(r->s, r->family, &mark, r->e);

	if (err < 0)
		return err;

	printf("mark: acknowledged\n");

	err = echo(r, 2, &x);

	if (err == 0)
		printf("echo: flags %#x, mark flags %#x\n", x.flags, x.marked);

	return err;
}

static int peer(const struct nlattr *nest)
{
	struct hush_nl_peer x;
	int err = hush_nl_peer_parse_nest(nest, &x);

	if (err == 0)
		address(x.addr);

	return err;
}

static int peers(struct netlinker_cursor c, int (*next)(struct netlinker_cursor *c, const struct nlattr **out))
{
	const char *sep = "";
	const struct nlattr *x;
	int err;

	printf("[");

	while ((err = next(&c, &x)) > 0) {
		printf("%s", sep);
		sep = ", ";

		err = peer(x);

		if (err < 0)
			return err;
	}

	printf("]");

	return err;
}

static int shown(const struct hush_nl_hush *x, void *arg)
{
	struct netlinker_cursor c = x->tag;
	const char *sep = "";
	uint32_t tag;
	int err = 0;

	(void)arg;

	printf("id %u, note %s, peer ", x->id, x->present.note ? x->note : "none");

	if (x->present.peer)
		err = peer(x->peer);
	else
		printf("none");

	printf(", tags [");

	while (err == 0 && (err = hush_nl_hush_tag_next(&c, &tag)) > 0) {
		printf("%s%u", sep, tag);
		sep = ", ";
		err = 0;
	}

	printf("], peers ");

	err = err < 0 ? err : peers(x->peers, hush_nl_hush_peers_next);

	printf(", hosts ");

	err = err < 0 ? err : peers(x->hosts, hush_nl_hush_hosts_next);

	printf("\n");

	return err;
}

static int show(const struct run *r, uint32_t id)
{
	struct hush_nl_show_do_req req = { { 1 }, id };

	return hush_nl_show_do(r->s, r->family, &req, shown, NULL, r->e);
}

static int sampled(const struct hush_nl_sample *x, void *arg)
{
	const unsigned char *blob = x->blob.data;
	size_t i;

	(void)arg;

	printf("small %u, half %u, word %" PRIu32 ", size %" PRIu64 ", delta %d, shift %d, offset %" PRId32
	       ", balance %" PRId64 ", count %" PRIu64 ", change %" PRId64 ", live %s, port %u, addr ",
	       x->small, x->half, x->word, x->size, x->delta, x->shift, x->offset, x->balance, x->count,
	       x->change, x->present.live ? "true" : "false", x->port);

	address(x->addr);

	printf(", label %s, blob [", x->label);

	for (i = 0; i < x->blob.len; i++)
		printf("%s%u", i ? ", " : "", blob[i]);

	printf("]\n");

	return 0;
}

static int unknown(const struct run *r)
{
	struct hush_nl_hush x;
	struct hush_nl_echo_call call = { keep, &x };
	struct nl_msg *m;
	int err = netlinker_start(r->s, r->family, HUSH_CMD_ECHO, HUSH_FAMILY_VERSION, 0, 16, r->e, &m);

	if (err < 0)
		return err;

	if (nla_put_u32(m, HUSH_A_ID, 1) < 0 || nla_put_flag(m, UNKNOWN) < 0)
		return -EMSGSIZE;

	return netlinker_run(r->s, hush_nl_echo_each, &call, r->e);
}

static int data(const char *name, const struct hush_nl_hush *x)
{
	const unsigned char *bytes = x->data.data;
	int ordered = 1;
	size_t i;

	for (i = 0; i < x->data.len; i++)
		ordered = ordered && bytes[i] == (i & 0xff);

	printf("%s: id %u, %zu bytes, in order: %s\n", name, x->id, x->data.len, ordered ? "true" : "false");

	return 0;
}

static int blob(const struct hush_nl_hush *x, void *arg)
{
	(void)arg;

	return data("blob", x);
}

static int bulk(const struct hush_nl_hush *x, void *arg)
{
	(void)arg;

	return data("bulk", x);
}

static int large(const struct run *r)
{
	struct hush_nl_blob_do_req small = { { 1, 1 }, 2, 32000 };
	struct hush_nl_bulk_do_req big = { { 1, 1 }, 3, 60000 };
	int err = hush_nl_blob_do(r->s, r->family, &small, blob, NULL, r->e);

	return err < 0 ? err : hush_nl_bulk_do(r->s, r->family, &big, bulk, NULL, r->e);
}

static int in_order(const struct run *r, uint32_t first, uint32_t n)
{
	struct hush_nl_hush x;
	uint32_t i;
	int err;

	for (i = 0; i < n; i++) {
		err = echo(r, first + i, &x);

		if (err < 0)
			return err;

		if (x.id != first + i)
			return 0;
	}

	return 1;
}

static int row(const struct run *r)
{
	char byte;
	int ordered = in_order(r, 1, ROW);
	ssize_t n;

	if (ordered < 0)
		return ordered;

	printf("%d echoes, in order: %s\n", ROW, ordered ? "true" : "false");

	n = recv(nl_socket_get_fd(r->s->sk), &byte, sizeof(byte), MSG_DONTWAIT | MSG_PEEK);

	printf("left over: %s\n", n < 0 && errno == EAGAIN ? "none" : "a message");

	return 0;
}

static int caller(int family, uint32_t first)
{
	struct netlinker_sock s = { NULL, NULL };
	struct netlinker_error e;
	struct run r = { &s, family, &e };
	int ordered = in_order(&r, first, EACH);

	netlinker_close(&s);

	return ordered == 1 ? 0 : 1;
}

static int parallel(const struct run *r)
{
	int failed = 0;
	int status;
	int i;

	for (i = 0; i < CALLERS; i++)
		if (fork() == 0)
			_exit(caller(r->family, 1 + i * EACH));

	for (i = 0; i < CALLERS; i++)
		failed += wait(&status) < 0 || !WIFEXITED(status) || WEXITSTATUS(status);

	printf("%d callers of %d echoes, each in order: %s\n", CALLERS, EACH, failed ? "false" : "true");

	return 0;
}

struct ids {
	uint32_t n;
	int ordered;
	int stop;
};

static int listed(const struct hush_nl_hush *x, void *arg)
{
	struct ids *ids = arg;

	ids->n++;
	ids->ordered = ids->ordered && x->id == ids->n;

	return ids->stop;
}

static int dumps(const struct run *r)
{
	struct ids all = { 0, 1, 0 };
	struct ids early = { 0, 1, 1 };
	int err = hush_nl_list_dump(r->s, r->family, listed, &all, r->e);

	if (err < 0)
		return err;

	printf("dump: %u ids, in order: %s\n", all.n, all.ordered ? "true" : "false");

	err = echoed(r, "echo", 4);

	if (err < 0)
		return err;

	hush_nl_list_dump(r->s, r->family, listed, &early, r->e);

	printf("left early: %u id\n", early.n);

	return echoed(r, "echo", 5);
}

static int twice(const struct run *r)
{
	struct hush_nl_twice_do_req req = { { 1 }, 7 };
	struct hush_nl_hush x;
	int err = hush_nl_twice_do(r->s, r->family, &req, keep, &x, r->e);

	if (err < 0)
		return err;

	printf("twice: id %u\n", x.id);

	err = echoed(r, "next", 8);

	return err < 0 ? err : echoed(r, "then", 9);
}

static int run(const char *name, const struct run *r)
{
	if (!strcmp(name, "missing"))
		return missing(r);

	if (!strcmp(name, "flags"))
		return flags(r);

	if (!strcmp(name, "show-odd"))
		return show(r, 3);

	if (!strcmp(name, "show-even"))
		return show(r, 4);

	if (!strcmp(name, "fails"))
		return show(r, 9);

	if (!strcmp(name, "out-of-range"))
		return show(r, 20000);

	if (!strcmp(name, "unknown"))
		return unknown(r);

	if (!strcmp(name, "sample"))
		return hush_nl_sample_do(r->s, r->family, sampled, NULL, r->e);

	if (!strcmp(name, "large"))
		return large(r);

	if (!strcmp(name, "row"))
		return row(r);

	if (!strcmp(name, "parallel"))
		return parallel(r);

	if (!strcmp(name, "dumps"))
		return dumps(r);

	if (!strcmp(name, "twice"))
		return twice(r);

	fprintf(stderr, "no case %s\n", name);

	return -EINVAL;
}

int main(int argc, char **argv)
{
	struct netlinker_sock s = { NULL, NULL };
	struct netlinker_error e;
	struct run r = { &s, 0, &e };
	int err;

	if (argc != 2) {
		fprintf(stderr, "usage: %s <case>\n", argv[0]);

		return 2;
	}

	memset(&e, 0, sizeof(e));

	r.family = netlinker_family(&s, HUSH_FAMILY_NAME);

	if (r.family < 0) {
		fprintf(stderr, "no hush family (%d): load the module first\n", r.family);

		return 1;
	}

	err = run(argv[1], &r);

	netlinker_close(&s);

	if (err < 0 && e.code < 0) {
		printf("errno %d: %s\n", -e.code, e.text);

		return 0;
	}

	if (err < 0) {
		fprintf(stderr, "%s: %d\n", argv[1], err);

		return 1;
	}

	return 0;
}
