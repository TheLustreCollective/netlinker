// SPDX-License-Identifier: MIT
#include <linux/module.h>
#include <linux/mutex.h>
#include <linux/slab.h>
#include <linux/spinlock.h>
#include <linux/string.h>

static char *fault = "";
module_param(fault, charp, 0444);
MODULE_PARM_DESC(fault, "The checker to make fire: kasan, lockdep, sleep or leak");

static size_t canary_size = 16;

static DEFINE_MUTEX(canary_a);
static DEFINE_MUTEX(canary_b);
static DEFINE_SPINLOCK(canary_lock);

static int __init canary_kasan(void)
{
	char *p = kmalloc(READ_ONCE(canary_size), GFP_KERNEL);

	if (!p)
		return -ENOMEM;

	p[READ_ONCE(canary_size)] = 1;

	kfree(p);

	return 0;
}

static int __init canary_lockdep(void)
{
	mutex_lock(&canary_a);
	mutex_lock(&canary_b);
	mutex_unlock(&canary_b);
	mutex_unlock(&canary_a);

	mutex_lock(&canary_b);
	mutex_lock(&canary_a);
	mutex_unlock(&canary_a);
	mutex_unlock(&canary_b);

	return 0;
}

static int __init canary_sleep(void)
{
	void *p;

	spin_lock(&canary_lock);
	p = kmalloc(READ_ONCE(canary_size), GFP_KERNEL);
	spin_unlock(&canary_lock);

	kfree(p);

	return 0;
}

static int __init canary_leak(void)
{
	char *p = kmalloc(READ_ONCE(canary_size), GFP_KERNEL);

	return p ? 0 : -ENOMEM;
}

static const struct {
	const char *name;
	int (*fire)(void);
} canary_faults[] __initconst = {
	{ "kasan", canary_kasan },
	{ "lockdep", canary_lockdep },
	{ "sleep", canary_sleep },
	{ "leak", canary_leak },
};

static int __init canary_init(void)
{
	size_t i;

	for (i = 0; i < ARRAY_SIZE(canary_faults); i++)
		if (!strcmp(fault, canary_faults[i].name))
			return canary_faults[i].fire();

	return -EINVAL;
}

static void __exit canary_exit(void)
{
}

module_init(canary_init);
module_exit(canary_exit);

MODULE_LICENSE("Dual MIT/GPL");
MODULE_DESCRIPTION("Makes one checker of a debug kernel fire on purpose, so the debug job proves that the checker is alive");
