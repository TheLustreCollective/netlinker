/* SPDX-License-Identifier: MIT */
#include "stock.h"
#include "step.h"

static int stock_nl_lists_dumpit(struct sk_buff *skb, struct netlink_callback *cb)
{
	(void)skb;
	(void)cb;

	return 0;
}

static int stock_nl_counters_dumpit(struct sk_buff *skb, struct netlink_callback *cb)
{
	struct counters counters = counters_case();
	struct stock_nl_counters_attrs x = { .counter = { counter_step, &counters } };

	return stock_nl_counters_dump_reply(skb, cb, &x);
}

static const struct dump_case cases[] = {
	{ "counters", stock_nl_counters_dumpit },
};

static int split(size_t limit)
{
	struct sk_buff request = { .cb = { .portid = 77 } };
	struct nlmsghdr nlh = { .nlmsg_seq = 9 };
	struct netlink_callback cb = { .skb = &request, .nlh = &nlh };
	struct counters counters = counters_case();
	struct stock_nl_counters_attrs x = { .counter = { counter_step, &counters } };
	size_t round;
	int err = 1;

	for (round = 0; err == 1 && round <= counters.n; round++) {
		struct sk_buff *skb = standin_skb(limit);

		if (!skb)
			return 3;

		err = round == 0 && is("behind") ? stock_nl_begin_event(skb, &cb) : 0;

		if (!err)
			err = stock_nl_counters_dump_reply(skb, &cb, &x);

		show(err, skb);
		nlmsg_free(skb);

		if (err == 1)
			counters.i--;
	}

	return 0;
}

int main(int argc, char **argv)
{
	char name[32];
	size_t limit;

	if (parse(argc, argv, name, sizeof(name), &limit))
		return 2;

	if (strcmp(name, "split") == 0)
		return split(limit);

	return dump(cases, ARRAY_SIZE(cases), name, limit);
}
