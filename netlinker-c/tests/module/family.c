// SPDX-License-Identifier: MIT
#include <linux/module.h>

#include <tally/family.h>

static int tally_nl_get_doit(struct sk_buff *skb, struct genl_info *info)
{
	return 0;
}

static int tally_nl_get_dumpit(struct sk_buff *skb, struct netlink_callback *cb)
{
	return 0;
}

static int tally_nl_reset_doit(struct sk_buff *skb, struct genl_info *info)
{
	return 0;
}

static int __init tally_init(void)
{
	return genl_register_family(&tally_nl_family);
}

static void __exit tally_exit(void)
{
	genl_unregister_family(&tally_nl_family);
}

module_init(tally_init);
module_exit(tally_exit);

MODULE_LICENSE("Dual MIT/GPL");
MODULE_DESCRIPTION("Builds the generated family header of the tally spec");
