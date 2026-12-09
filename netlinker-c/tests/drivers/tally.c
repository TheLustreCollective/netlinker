#include <inttypes.h>
#include <stdio.h>
#include <string.h>

#include <hush.h>
#include <tally.h>

struct ids {
	unsigned int n;
	int ordered;
};

static void address(uint32_t x)
{
	printf("%u.%u.%u.%u", x >> 24, x >> 16 & 0xff, x >> 8 & 0xff, x & 0xff);
}

static int peer(const struct nlattr *nest)
{
	struct tally_nl_peer x;
	int err = nest ? tally_nl_peer_parse_nest(nest, &x) : -EPROTO;

	if (err < 0)
		return err;

	address(x.addr);

	return 0;
}

static int via(const struct nlattr *nest)
{
	struct tally_nl_via x;
	int err = nest ? tally_nl_via_parse_nest(nest, &x) : -EPROTO;

	if (err < 0)
		return err;

	if (x.present.peer && !x.present.port) {
		printf("peer ");

		return peer(x.peer);
	}

	if (x.present.port && !x.present.peer) {
		printf("port %u", x.port);

		return 0;
	}

	return -EPROTO;
}

static int tags(struct netlinker_cursor c)
{
	const char *sep = "";
	uint32_t x;
	int err;

	printf("[");

	while ((err = tally_nl_tally_tag_next(&c, &x)) > 0) {
		printf("%s%u", sep, x);
		sep = ", ";
	}

	printf("]");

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

static int tally(const struct tally_nl_tally *x, void *arg)
{
	int err;

	(void)arg;

	printf("id %u, name %s, mode %s, limit ", x->id, x->name, tally_mode_str(x->mode));

	if (x->present.limit)
		printf("%" PRIu64, x->limit);
	else
		printf("none");

	printf(", note %s, peer ", x->present.note ? x->note : "none");

	err = peer(x->peer);

	if (err < 0)
		return err;

	printf(", via ");

	err = via(x->via);

	if (err < 0)
		return err;

	printf(", tags ");

	err = tags(x->tag);

	printf("\n");

	return err;
}

static int walk(const struct tally_nl_tally *x, void *arg)
{
	int err;

	(void)arg;

	printf("tags ");

	err = tags(x->tag);

	if (err < 0)
		return err;

	printf(", peers ");

	err = peers(x->peers, tally_nl_tally_peers_next);

	printf("\n");

	return err;
}

static int hosts(const struct tally_nl_tally *x, void *arg)
{
	int err;

	(void)arg;

	printf("hosts ");

	err = peers(x->hosts, tally_nl_tally_hosts_next);

	printf("\n");

	return err;
}

static int sample(const struct tally_nl_sample *x, void *arg)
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

static int count(const struct tally_nl_tally *x, void *arg)
{
	struct ids *ids = arg;

	ids->n++;
	ids->ordered = ids->ordered && x->id == ids->n;

	return 0;
}

static int echoed(const struct hush_nl_hush *x, void *arg)
{
	(void)arg;

	printf("echo: id %u\n", x->id);

	return 0;
}

/* A mute with no reply, then an echo on the same socket. */
static int hush(struct netlinker_sock *s, struct netlinker_error *e)
{
	struct hush_nl_mute_do_req mute = { { 1 }, 5 };
	struct hush_nl_echo_do_req echo = { { 1 }, 6 };
	const struct nl_sock *sk;
	int family = netlinker_family(s, HUSH_FAMILY_NAME);
	int err;

	if (family < 0)
		return family;

	sk = s->sk;
	err = hush_nl_mute_do(s, family, &mute, NULL, NULL, e);

	if (err == -ENOMSG)
		printf("mute: no reply\n");
	else
		printf("mute: %d\n", err);

	err = hush_nl_echo_do(s, family, &echo, echoed, NULL, e);

	if (err == 0)
		printf("same socket: %s\n", s->sk == sk ? "yes" : "no");

	return err;
}

static int run(const char *name, struct netlinker_sock *s, int family, struct netlinker_error *e)
{
	struct tally_nl_get_do_req req;
	struct tally_nl_get_dump_req filter;
	struct ids ids = { 0, 1 };
	int err;

	memset(&req, 0, sizeof(req));
	req.present.id = 1;
	req.id = 1;

	memset(&filter, 0, sizeof(filter));

	if (!strcmp(name, "one"))
		return tally_nl_get_do(s, family, &req, tally, NULL, e);

	if (!strcmp(name, "each"))
		return tally_nl_get_dump(s, family, &filter, tally, NULL, e);

	if (!strcmp(name, "busy")) {
		filter.present.mode = 1;
		filter.mode = TALLY_MODE_BUSY;

		return tally_nl_get_dump(s, family, &filter, tally, NULL, e);
	}

	if (!strcmp(name, "reset")) {
		err = tally_nl_reset_do(s, family, e);

		if (!err)
			printf("acknowledged\n");

		return err;
	}

	if (!strcmp(name, "walk"))
		return tally_nl_walk_dump(s, family, walk, NULL, e);

	if (!strcmp(name, "hosts"))
		return tally_nl_walk_dump(s, family, hosts, NULL, e);

	if (!strcmp(name, "sample"))
		return tally_nl_sample_do(s, family, sample, NULL, e);

	if (!strcmp(name, "count")) {
		err = tally_nl_count_dump(s, family, count, &ids, e);

		if (!err)
			printf("%u records, in order: %s\n", ids.n, ids.ordered ? "true" : "false");

		return err;
	}

	if (!strcmp(name, "id-zero")) {
		req.id = 0;

		return tally_nl_get_do(s, family, &req, tally, NULL, e);
	}

	if (!strcmp(name, "limit-low")) {
		req.present.limit = 1;
		req.limit = 5;

		return tally_nl_get_do(s, family, &req, tally, NULL, e);
	}

	if (!strcmp(name, "offset-high")) {
		req.present.offset = 1;
		req.offset = 0;

		return tally_nl_get_do(s, family, &req, tally, NULL, e);
	}

	if (!strcmp(name, "hush"))
		return hush(s, e);

	if (!strcmp(name, "no-such-id")) {
		req.id = 9;

		return tally_nl_get_do(s, family, &req, tally, NULL, e);
	}

	fprintf(stderr, "no case %s\n", name);

	return -EINVAL;
}

int main(int argc, char **argv)
{
	struct netlinker_sock s = { NULL, NULL };
	struct netlinker_error e;
	int family;
	int err;

	if (argc != 2) {
		fprintf(stderr, "usage: %s <case>\n", argv[0]);

		return 2;
	}

	memset(&e, 0, sizeof(e));

	family = netlinker_family(&s, TALLY_FAMILY_NAME);

	if (family < 0) {
		fprintf(stderr, "no tally family (%d): load the module first\n", family);

		return 1;
	}

	err = run(argv[1], &s, family, &e);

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
