// SPDX-License-Identifier: MIT
#include <linux/module.h>

#include <ledger/family.h>

int ledger_lock(const struct genl_split_ops *ops, struct sk_buff *skb,
		struct genl_info *info)
{
	return 0;
}

void ledger_unlock(const struct genl_split_ops *ops, struct sk_buff *skb,
		   struct genl_info *info)
{
}

int ledger_walk_start(struct netlink_callback *cb)
{
	return 0;
}

int ledger_walk_done(struct netlink_callback *cb)
{
	return 0;
}

static int ledger_nl_get_doit(struct sk_buff *skb, struct genl_info *info)
{
	return info->attrs[LEDGER_A_ID] ? 0 : -EINVAL;
}

static int ledger_nl_get_dumpit(struct sk_buff *skb, struct netlink_callback *cb)
{
	return 0;
}

static int ledger_nl_put_doit(struct sk_buff *skb, struct genl_info *info)
{
	return info->attrs[LEDGER_A_DATA] ? 0 : -EINVAL;
}

static int ledger_nl_scan_dumpit(struct sk_buff *skb, struct netlink_callback *cb)
{
	return 0;
}

static int ledger_nl_flush_doit(struct sk_buff *skb, struct genl_info *info)
{
	return 0;
}

static int __init ledger_init(void)
{
	return genl_register_family(&ledger_nl_family);
}

static void __exit ledger_exit(void)
{
	genl_unregister_family(&ledger_nl_family);
}

module_init(ledger_init);
module_exit(ledger_exit);

MODULE_LICENSE("Dual MIT/GPL");
MODULE_DESCRIPTION("Builds the generated split operation table of the ledger spec");
