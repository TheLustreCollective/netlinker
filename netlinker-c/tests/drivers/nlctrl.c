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

	err = nlctrl_nl_new_family_do(&s, NLCTRL_ID, &e);
	printf("refused: %d, error code: %d, same: %s\n", err, e.code, err == e.code ? "yes" : "no");

	netlinker_close(&s);

	return 0;
}
