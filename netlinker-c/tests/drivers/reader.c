/* SPDX-License-Identifier: MIT */
#include <inttypes.h>
#include <stdio.h>

#include "intake_nl_policy.h"

static union {
	struct nlmsghdr nlh;
	unsigned char bytes[65536];
} in;

static void failed(int err, const struct netlink_ext_ack *ack)
{
	long at = ack->bad_attr ? (long)((const unsigned char *)ack->bad_attr - in.bytes) : -1;

	printf("error %d at %ld", err, at);

	if (ack->_msg)
		printf(": %s", ack->_msg);

	printf("\n");
}

static void shelf(const struct nlattr *nest)
{
	struct netlink_ext_ack ack = { 0 };
	struct intake_nl_shelf_req x;
	struct intake_nl_cursor c;
	u32 slot;
	int err = intake_nl_shelf_req_parse_nest(nest, &x, &ack);

	if (err) {
		failed(err, &ack);
		return;
	}

	printf(" { row present=%u %u slot present=%u:", x.present.row, x.row, x.present.slot);

	c = x.slot;

	while (intake_nl_shelf_req_slot_next(&c, &slot))
		printf(" %" PRIu32, slot);

	printf(" }");
}

static void owner(const struct nlattr *nest)
{
	struct netlink_ext_ack ack = { 0 };
	struct intake_nl_owner_req x;
	struct intake_nl_home_req home;
	int err = intake_nl_owner_req_parse_nest(nest, &x, &ack);

	if (err) {
		failed(err, &ack);
		return;
	}

	printf("owner uid present=%u %" PRIu32 "\n", x.present.uid, x.uid);

	if (!x.present.home)
		return;

	err = intake_nl_home_req_parse_nest(x.home, &home, &ack);

	if (err) {
		failed(err, &ack);
		return;
	}

	printf("owner home path present=%u %s\n", home.present.path, home.present.path ? home.path : "");
}

static void put(void)
{
	struct netlink_ext_ack ack = { 0 };
	struct intake_nl_put_req x;
	struct intake_nl_cursor c;
	const struct nlattr *nest;
	const char *label;
	u32 tag;
	u16 i;
	int err = intake_nl_put_req_parse(&in.nlh, &x, &ack);

	if (err) {
		failed(err, &ack);
		return;
	}

	printf("ok\n");

	if (x.present.small)
		printf("small %" PRIu8 "\n", x.small);

	if (x.present.half)
		printf("half %" PRIu16 "\n", x.half);

	if (x.present.id)
		printf("id %" PRIu32 "\n", x.id);

	if (x.present.size)
		printf("size %" PRIu64 "\n", x.size);

	if (x.present.delta)
		printf("delta %" PRId8 "\n", x.delta);

	if (x.present.shift)
		printf("shift %" PRId16 "\n", x.shift);

	if (x.present.offset)
		printf("offset %" PRId32 "\n", x.offset);

	if (x.present.balance)
		printf("balance %" PRId64 "\n", x.balance);

	if (x.present.count)
		printf("count %" PRIu64 "\n", x.count);

	if (x.present.change)
		printf("change %" PRId64 "\n", x.change);

	if (x.present.port)
		printf("port %" PRIu16 "\n", x.port);

	if (x.present.addr)
		printf("addr %#" PRIx32 "\n", x.addr);

	if (x.present.state)
		printf("state %d\n", (int)x.state);

	if (x.present.live)
		printf("live\n");

	if (x.present.name)
		printf("name %s\n", x.name);

	if (x.present.blob) {
		printf("blob");

		for (i = 0; i < x.blob.len; i++)
			printf(" %02x", ((const unsigned char *)x.blob.data)[i]);

		printf("\n");
	}

	if (x.present.owner)
		owner(x.owner);

	printf("tag present=%u:", x.present.tag);

	c = x.tag;

	while (intake_nl_put_req_tag_next(&c, &tag))
		printf(" %" PRIu32, tag);

	printf("\nlabel present=%u:", x.present.label);

	c = x.label;

	while (intake_nl_put_req_label_next(&c, &label))
		printf(" %s", label);

	printf("\nshelf present=%u:", x.present.shelf);

	c = x.shelf;

	while (intake_nl_put_req_shelf_next(&c, &nest))
		shelf(nest);

	printf("\n");
}

struct callback {
	long args[6];
};

static void call(struct callback *cb, int n, int most)
{
	struct intake_nl_cursor c;
	u32 tag;

	memcpy(&c, cb->args, sizeof(c));

	printf("call %d:", n);

	while (most-- && intake_nl_get_dump_req_tag_next(&c, &tag))
		printf(" %" PRIu32, tag);

	printf("\n");

	memcpy(cb->args, &c, sizeof(c));
}

static void dump(void)
{
	struct netlink_ext_ack ack = { 0 };
	struct intake_nl_get_dump_req x;
	struct callback cb = { { 0 } };
	int err = intake_nl_get_dump_req_parse(&in.nlh, &x, &ack);

	if (err) {
		failed(err, &ack);
		return;
	}

	printf("state present=%u %d\n", x.present.state, (int)x.state);

	memcpy(cb.args, &x.tag, sizeof(x.tag));
	memset(&x, 0xa5, sizeof(x));

	call(&cb, 1, 2);
	call(&cb, 2, -1);
}

int main(int argc, char **argv)
{
	size_t n = fread(in.bytes, 1, sizeof(in.bytes), stdin);

	if (argc != 2 || n < NLMSG_HDRLEN + GENL_HDRLEN || n != in.nlh.nlmsg_len)
		return 2;

	if (!strcmp(argv[1], "put"))
		put();
	else if (!strcmp(argv[1], "dump"))
		dump();
	else
		return 2;

	return 0;
}
