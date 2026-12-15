#pragma once

#include <stddef.h>
#include <sys/types.h>
#include <sys/uio.h>

typedef unsigned int socklen_t;

int setsockopt(int fd, int level, int name, const void *value, socklen_t len);

#define AF_NETLINK 16
#define MSG_PEEK 0x2
#define MSG_TRUNC 0x20
#define MSG_DONTWAIT 0x40

struct sockaddr;

struct msghdr {
	void *msg_name;
	socklen_t msg_namelen;
	struct iovec *msg_iov;
	size_t msg_iovlen;
	void *msg_control;
	size_t msg_controllen;
	int msg_flags;
};

ssize_t sendto(int fd, const void *data, size_t len, int flags, const struct sockaddr *to,
	       socklen_t tolen);

ssize_t recv(int fd, void *data, size_t len, int flags);

ssize_t recvmsg(int fd, struct msghdr *msg, int flags);
