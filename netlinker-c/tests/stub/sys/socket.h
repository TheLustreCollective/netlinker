#pragma once

#include <stddef.h>
#include <sys/types.h>

typedef unsigned int socklen_t;

int setsockopt(int fd, int level, int name, const void *value, socklen_t len);

#define AF_NETLINK 16

struct sockaddr;

ssize_t sendto(int fd, const void *data, size_t len, int flags, const struct sockaddr *to,
	       socklen_t tolen);
