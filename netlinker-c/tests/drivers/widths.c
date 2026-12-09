/* SPDX-License-Identifier: MIT */
#include <inttypes.h>
#include <stdio.h>

#include <reader.h>

static void put(const char *name, const struct reader_nl_set_do_req *req)
{
	struct nl_msg *m = nlmsg_alloc_size(NETLINKER_REQUEST);
	const struct nlmsghdr *h;

	if (!m || !genlmsg_put(m, NL_AUTO_PORT, NL_AUTO_SEQ, 1, 0, 0, 1, 1) ||
	    reader_nl_set_do_put(m, req) < 0) {
		printf("%s: no put\n", name);
		nlmsg_free(m);

		return;
	}

	h = nlmsg_hdr(m);

	printf("%s: %d\n", name, nla_len(nlmsg_attrdata(h, GENL_HDRLEN)));

	nlmsg_free(m);
}

int main(void)
{
	struct reader_nl_set_do_req uint_small = { .present.uint = 1, .uint = UINT32_MAX };
	struct reader_nl_set_do_req uint_large = { .present.uint = 1, .uint = (uint64_t)UINT32_MAX + 1 };
	struct reader_nl_set_do_req sint_small = { .present.sint = 1, .sint = INT32_MIN };
	struct reader_nl_set_do_req sint_large = { .present.sint = 1, .sint = (int64_t)INT32_MIN - 1 };

	put("uint 4294967295", &uint_small);
	put("uint 4294967296", &uint_large);
	put("sint -2147483648", &sint_small);
	put("sint -2147483649", &sint_large);

	return 0;
}
