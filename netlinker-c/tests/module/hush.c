// SPDX-License-Identifier: MIT
#include <linux/module.h>
#include <net/genetlink.h>

#include <hush/family.h>

#include "register.h"

static int hush_id(struct genl_info *info, u32 *id)
{
	struct nlattr *tb[HUSH_A_MAX + 1];
	int err = nlmsg_parse(info->nlhdr, GENL_HDRLEN, tb, HUSH_A_MAX, hush_echo_nl_policy,
			      info->extack);

	if (err)
		return err;

	if (!tb[HUSH_A_ID]) {
		NL_SET_ERR_MSG(info->extack, "the request has no id");

		return -EINVAL;
	}

	*id = nla_get_u32(tb[HUSH_A_ID]);

	return 0;
}

static int hush_nl_echo_doit(struct sk_buff *skb, struct genl_info *info)
{
	struct hush_nl_echo_attrs x;
	int err = hush_id(info, &x.id);

	if (err)
		return err;

	return hush_nl_echo_do_reply(info, &x);
}

/* The bug that the test needs: success with no reply. */
static int hush_nl_mute_doit(struct sk_buff *skb, struct genl_info *info)
{
	u32 id;

	return hush_id(info, &id);
}

int hush_register(void)
{
	return genl_register_family(&hush_nl_family);
}

void hush_unregister(void)
{
	genl_unregister_family(&hush_nl_family);
}
