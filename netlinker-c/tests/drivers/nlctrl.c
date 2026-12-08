#include <stdio.h>

#include <nlctrl.h>

#define NLCTRL_ID 16

struct count {
	int families;
	int stop;
};

static int each(const struct nlctrl_nl_family *x, void *arg)
{
	struct count *c = arg;

	c->families++;

	if (!c->stop && x->present.id && x->id == NLCTRL_ID && x->present.name)
		printf("family %d: %s\n", NLCTRL_ID, x->name);

	return c->stop;
}

static int one(const struct nlctrl_nl_family *x, void *arg)
{
	int *replies = arg;

	(void)x;

	*replies += 1;

	return 0;
}

static const char *state(const struct netlinker_sock *s)
{
	return s->sk ? "open" : "closed";
}

int main(void)
{
	struct netlinker_sock s = { NULL, NULL };
	struct nlctrl_nl_get_family_do_req req;
	struct netlinker_error e;
	struct count all = { 0, 0 };
	struct count first = { 0, 1 };
	struct count again = { 0, 0 };
	struct count after = { 0, 0 };
	struct nlctrl_nl_get_family_call call;
	struct netlinker_io *io;
	struct nl_msg *m;
	struct nl_msg *msg;
	size_t size;
	int replies;
	int same = 0;
	int err;

	err = nlctrl_nl_get_family_dump(&s, NLCTRL_ID, each, &all, &e);
	printf("dump: %d, more than one family: %s, socket %s\n", err,
	       all.families > 1 ? "yes" : "no", state(&s));

	err = nlctrl_nl_get_family_dump(&s, NLCTRL_ID, each, &first, &e);
	printf("stopped dump: %d, families: %d, socket %s\n", err, first.families, state(&s));

	err = nlctrl_nl_get_family_dump(&s, NLCTRL_ID, each, &again, &e);
	printf("second dump: %d, same families: %s, socket %s\n", err,
	       again.families == all.families ? "yes" : "no", state(&s));

	memset(&req, 0, sizeof(req));
	req.present.name = 1;
	req.name = "nlctrl";

	err = nlctrl_nl_get_family_do(&s, NLCTRL_ID, &req, each, &again, &e);
	printf("do: %d\n", err);

	io = s.io;
	msg = s.io->msg;
	replies = 0;

	for (int i = 0; i < 1000; i++)
		if (nlctrl_nl_get_family_do(&s, NLCTRL_ID, &req, one, &replies, &e) == 0 &&
		    s.io == io && s.io->msg == msg)
			same++;

	printf("1000 do: %d with the same buffers, replies: %d\n", same, replies);

	req.name = "no-such-family";
	err = nlctrl_nl_get_family_do(&s, NLCTRL_ID, &req, one, &replies, &e);
	printf("do with no reply: %d, error code: %d, socket %s\n", err, e.code, state(&s));

	req.name = "nlctrl";
	err = nlctrl_nl_get_family_do(&s, NLCTRL_ID, &req, one, &replies, &e);
	printf("do after the error: %d, replies: %d\n", err, replies);

	err = nlctrl_nl_get_family_dump(&s, NLCTRL_ID, each, &after, &e);
	printf("dump after a do: %d, same families: %s\n", err,
	       after.families == all.families ? "yes" : "no");

	size = nlctrl_nl_get_family_do_size(&req);
	m = netlinker_message(NLCTRL_ID, NLCTRL_CMD_GET_FAMILY, NLCTRL_FAMILY_VERSION, 0, size);
	call.fn = one;
	call.arg = &replies;

	if (!netlinker_fits(size) || (m && nlctrl_nl_get_family_do_put(m, &req) < 0))
		err = netlinker_drop(m, &e);
	else
		err = netlinker_request(&s, m, nlctrl_nl_get_family_each, &call, &e);

	printf("request of a 0.8.0 header: %d, replies: %d\n", err, replies);

	err = nlctrl_nl_new_family_do(&s, NLCTRL_ID, &e);
	printf("refused: %d, error code: %d, same: %s\n", err, e.code, err == e.code ? "yes" : "no");

	netlinker_close(&s);

	return 0;
}
