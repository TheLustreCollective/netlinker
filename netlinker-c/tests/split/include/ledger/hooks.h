/* SPDX-License-Identifier: MIT */
#ifndef LEDGER_HOOKS_H
#define LEDGER_HOOKS_H

#include <net/genetlink.h>

int ledger_lock(const struct genl_split_ops *ops, struct sk_buff *skb,
		struct genl_info *info);
void ledger_unlock(const struct genl_split_ops *ops, struct sk_buff *skb,
		   struct genl_info *info);
int ledger_walk_start(struct netlink_callback *cb);
int ledger_walk_done(struct netlink_callback *cb);

#endif /* LEDGER_HOOKS_H */
