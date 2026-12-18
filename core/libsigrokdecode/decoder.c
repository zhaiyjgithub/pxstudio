/*
 * This file is part of the libsigrokdecode project.
 *
 * Copyright (C) 2010 Uwe Hermann <uwe@hermann-uwe.de>
 * Copyright (C) 2012 Bert Vermeulen <bert@biot.com>
 * Copyright (C) 2019 DreamSourceLab <support@dreamsourcelab.com>
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU General Public License as published by
 * the Free Software Foundation, either version 3 of the License, or
 * (at your option) any later version.
 *
 * This program is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
 * GNU General Public License for more details.
 *
 * You should have received a copy of the GNU General Public License
 * along with this program.  If not, see <http://www.gnu.org/licenses/>.
 */

#include "config.h"
#include "libsigrokdecode-internal.h"
#include "libsigrokdecode.h"
#include "log.h"
#include "dll_registry.h"
#include <glib.h>

#ifdef _WIN32
#include <windows.h>
#else
#include <dlfcn.h>
#endif

/**
 * @file
 *
 * Listing, loading, unloading, and handling protocol decoders.
 */

/**
 * @defgroup grp_decoder Protocol decoders
 *
 * Handling protocol decoders.
 *
 * @{
 */

/** @cond PRIVATE */

/*
        The list of loaded protocol decoders.
        Is srd_decoder* type
*/
static GSList* pd_list = NULL;

/* srd.c */
extern SRD_PRIV GSList* searchpaths;

/* session.c */
extern SRD_PRIV GSList* sessions;
extern SRD_PRIV int max_session_id;


/** @endcond */

static gboolean srd_check_init(void)
{
    if (max_session_id < 0) {
        srd_err("Library is not initialized.");
        return FALSE;
    } else
        return TRUE;
}

/**
 * Returns the list of loaded protocol decoders.
 *
 * This is a GSList of pointers to struct srd_decoder items.
 *
 * @return List of decoders, NULL if none are supported or loaded.
 *
 * @since 0.2.0
 */
SRD_API const GSList* srd_decoder_list(void)
{
    return pd_list;
}

/**
 * Get the decoder with the specified ID.
 *
 * @param id The ID string of the decoder to return.
 *
 * @return The decoder with the specified ID, or NULL if not found.
 *
 * @since 0.1.0
 */
SRD_API struct srd_decoder* srd_decoder_get_by_id(const char* id)
{
    GSList* l;
    struct srd_decoder* dec;

    for (l = pd_list; l; l = l->next) {
        dec = l->data;
        if (!strcmp(dec->id, id))
            return dec;
    }

    return NULL;
}

static void channel_free(void* data)
{
    struct srd_channel* ch = data;

    if (!ch)
        return;

    safe_free(ch->desc);
    safe_free(ch->name);
    safe_free(ch->id);
    safe_free(ch->idn);
    g_free(ch);
}

static void variant_free(void* data)
{
    GVariant* var = data;

    if (!var)
        return;

    g_variant_unref(var);
}

static void annotation_row_free(void* data)
{
    struct srd_decoder_annotation_row* row = data;

    if (!row)
        return;

    g_slist_free(row->ann_classes);
    g_free(row->desc);
    g_free(row->id);
    g_free(row);
}

static void decoder_option_free(void* data)
{
    struct srd_decoder_option* opt = data;

    if (!opt)
        return;

    g_slist_free_full(opt->values, &variant_free);
    variant_free(opt->def);
    safe_free(opt->desc);
    safe_free(opt->id);
    safe_free(opt->idn);
    g_free(opt);
}

static struct srd_channel* c_decoder_channel_copy(const struct srd_channel* src)
{
    struct srd_channel* ch;

    if (!src)
        return NULL;

    ch = g_malloc0(sizeof(struct srd_channel));
    ch->id = g_strdup(src->id);
    ch->name = g_strdup(src->name);
    ch->desc = g_strdup(src->desc);
    ch->order = src->order;
    ch->type = src->type;
    ch->idn = g_strdup(src->idn);

    return ch;
}

static struct srd_decoder_option* c_decoder_option_copy(
    const struct srd_decoder_option* src)
{
    struct srd_decoder_option* opt;
    GSList* value;

    if (!src)
        return NULL;

    opt = g_malloc0(sizeof(struct srd_decoder_option));
    opt->id = g_strdup(src->id);
    opt->idn = g_strdup(src->idn);
    opt->desc = g_strdup(src->desc);
    if (src->def)
        opt->def = g_variant_ref_sink(src->def);

    for (value = src->values; value; value = value->next) {
        if (value->data)
            opt->values = g_slist_append(opt->values,
                g_variant_ref_sink(value->data));
    }

    return opt;
}

static void decoder_free(struct srd_decoder* dec)
{
    if (!dec)
        return;

    g_slist_free_full(dec->options, &decoder_option_free);
    g_slist_free_full(dec->binary, (GDestroyNotify)&g_strfreev);
    g_slist_free_full(dec->annotation_rows, &annotation_row_free);
    g_slist_free_full(dec->annotations, (GDestroyNotify)&g_strfreev);
    g_slist_free_full(dec->opt_channels, &channel_free);
    g_slist_free_full(dec->channels, &channel_free);

    g_slist_free_full(dec->outputs, g_free);
    g_slist_free_full(dec->inputs, g_free);
    g_slist_free_full(dec->tags, g_free);
    g_free(dec->license);
    g_free(dec->desc);
    g_free(dec->longname);
    g_free(dec->name);
    g_free(dec->id);

    g_free(dec);
}

/**
 * Return a protocol decoder's docstring.
 *
 * @param dec The loaded protocol decoder.
 *
 * @return A newly allocated buffer containing the protocol decoder's
 *         documentation. The caller is responsible for free'ing the buffer.
 *
 * @since 0.1.0
 */
SRD_API char* srd_decoder_doc_get(const struct srd_decoder* dec)
{
    if (!srd_check_init())
        return NULL;

    if (!dec)
        return NULL;

    return g_strdup(dec->desc ? dec->desc : "");
}

/**
 * Unload the specified protocol decoder.
 *
 * @param dec The struct srd_decoder to be unloaded.
 *
 * @return SRD_OK upon success, a (negative) error code otherwise.
 *
 * @since 0.1.0
 */
SRD_API int srd_decoder_unload(struct srd_decoder* dec)
{
    struct srd_session* sess;
    GSList* l;

    if (!srd_check_init())
        return SRD_ERR;

    if (!dec)
        return SRD_ERR_ARG;

    /*
     * Since any instances of this decoder need to be released as well,
     * but they could be anywhere in the stack, just free the entire
     * stack. A frontend reloading a decoder thus has to restart all
     * instances, and rebuild the stack.
     */
    for (l = sessions; l; l = l->next) {
        sess = l->data;
        srd_inst_free_all(sess);
    }

    /* Remove the PD from the list of loaded decoders. */
    pd_list = g_slist_remove(pd_list, dec);

    decoder_free(dec);

    return SRD_OK;
}

/**
 * Load all installed protocol decoders.
 *
 * @return SRD_OK upon success, a (negative) error code otherwise.
 *
 * @since 0.1.0
 */
SRD_API int srd_decoder_load_all(void)
{
    if (!srd_check_init())
        return SRD_ERR;

    srd_c_decoder_load_all();

    return SRD_OK;
}

static void srd_decoder_unload_cb(void* arg, void* ignored)
{
    (void)ignored;

    srd_decoder_unload((struct srd_decoder*)arg);
}

/**
 * Unload all loaded protocol decoders.
 *
 * @return SRD_OK upon success, a (negative) error code otherwise.
 *
 * @since 0.1.0
 */
SRD_API int srd_decoder_unload_all(void)
{
    g_slist_foreach(pd_list, srd_decoder_unload_cb, NULL);
    g_slist_free(pd_list);
    pd_list = NULL;

    return SRD_OK;
}

SRD_API int srd_c_decoder_register(struct srd_c_decoder* dec)
{
    struct srd_decoder* d;
    int i;

    if (!dec || !dec->id)
        return SRD_ERR_ARG;

    d = g_malloc0(sizeof(struct srd_decoder));
    if (!d)
        return SRD_ERR_MALLOC;

    d->id = g_strdup(dec->id);
    d->name = g_strdup(dec->name ? dec->name : dec->id);
    d->longname = g_strdup(dec->longname ? dec->longname : dec->name);
    d->desc = g_strdup(dec->desc ? dec->desc : "");
    d->license = g_strdup(dec->license ? dec->license : "gplv2+");
    d->is_c_decoder = TRUE;
    d->c_dec = dec;

    d->channels = NULL;
    if (dec->num_channels > 0 && dec->channels) {
        for (i = 0; i < dec->num_channels; i++) {
            struct srd_channel* ch = c_decoder_channel_copy(&dec->channels[i]);
            d->channels = g_slist_append(d->channels, ch);
        }
    }
    d->opt_channels = NULL;
    if (dec->num_optional_channels > 0 && dec->optional_channels) {
        for (i = 0; i < dec->num_optional_channels; i++) {
            struct srd_channel* ch =
                c_decoder_channel_copy(&dec->optional_channels[i]);
            d->opt_channels = g_slist_append(d->opt_channels, ch);
        }
    }
    d->options = NULL;
    if (dec->num_options > 0 && dec->options) {
        for (i = 0; i < dec->num_options; i++) {
            struct srd_decoder_option* o =
                c_decoder_option_copy(&dec->options[i]);
            d->options = g_slist_append(d->options, o);
        }
    }

    d->annotations = NULL;
    if (dec->num_annotations > 0 && dec->ann_labels) {
        for (i = 0; i < dec->num_annotations; i++) {
            char** pair = g_malloc0(3 * sizeof(char*));
            pair[0] = dec->ann_labels[i][1] ? g_strdup(dec->ann_labels[i][1]) : NULL;
            pair[1] = dec->ann_labels[i][2] ? g_strdup(dec->ann_labels[i][2]) : NULL;
            d->annotations = g_slist_append(d->annotations, pair);
            int ann_type = i + 7;
            if (dec->ann_labels[i][0] && dec->ann_labels[i][0][0] != '\0') {
                int parsed = atoi(dec->ann_labels[i][0]);
                if (parsed > 0)
                    ann_type = parsed;
            }
            d->ann_types = g_slist_append(d->ann_types, GINT_TO_POINTER(ann_type));
        }
    }

    d->annotation_rows = NULL;
    if (dec->num_annotation_rows > 0 && dec->annotation_rows) {
        for (i = 0; i < dec->num_annotation_rows; i++) {
            struct srd_decoder_annotation_row* r = g_malloc0(sizeof(struct srd_decoder_annotation_row));
            r->id = g_strdup(dec->annotation_rows[i].id ? dec->annotation_rows[i].id : "");
            r->desc = g_strdup(dec->annotation_rows[i].desc ? dec->annotation_rows[i].desc : "");
            r->ann_classes = NULL;
            if (dec->annotation_rows[i].ann_classes && dec->annotation_rows[i].num_ann_classes > 0) {
                int j;
                for (j = 0; j < dec->annotation_rows[i].num_ann_classes; j++) {
                    r->ann_classes = g_slist_append(r->ann_classes,
                        GSIZE_TO_POINTER(dec->annotation_rows[i].ann_classes[j]));
                }
            }
            d->annotation_rows = g_slist_append(d->annotation_rows, r);
        }
    }

    d->binary = NULL;
    if (dec->num_binary > 0 && dec->binary) {
        for (i = 0; i < dec->num_binary; i++) {
            char** pair = g_malloc0(3 * sizeof(char*));
            pair[0] = g_strdup(dec->binary[i].id ? dec->binary[i].id : "");
            pair[1] = g_strdup(dec->binary[i].desc ? dec->binary[i].desc : "");
            d->binary = g_slist_append(d->binary, pair);
        }
    }

    d->inputs = NULL;
    if (dec->num_inputs > 0 && dec->inputs) {
        for (i = 0; i < dec->num_inputs; i++) {
            d->inputs = g_slist_append(d->inputs, g_strdup(dec->inputs[i]));
        }
    }

    d->outputs = NULL;
    if (dec->num_outputs > 0 && dec->outputs) {
        for (i = 0; i < dec->num_outputs; i++) {
            d->outputs = g_slist_append(d->outputs, g_strdup(dec->outputs[i]));
        }
    }

    d->tags = NULL;
    if (dec->num_tags > 0 && dec->tags) {
        for (i = 0; i < dec->num_tags; i++) {
            d->tags = g_slist_append(d->tags, g_strdup(dec->tags[i]));
        }
    }

    pd_list = g_slist_append(pd_list, d);
    srd_dbg("Registered C decoder %s.", dec->id);

    return SRD_OK;
}

static GSList *c_decoder_paths = NULL;

SRD_API int srd_c_decoder_path_set(const char* path)
{
    g_slist_free_full(c_decoder_paths, g_free);
    c_decoder_paths = NULL;
    if (path)
        c_decoder_paths = g_slist_append(c_decoder_paths, g_strdup(path));
    return SRD_OK;
}

SRD_API int srd_c_decoder_path_add(const char *path)
{
    if (!path)
        return SRD_ERR_ARG;
    GSList *l;
    for (l = c_decoder_paths; l; l = l->next) {
        if (g_strcmp0((const char *)l->data, path) == 0)
            return SRD_OK;
    }
    c_decoder_paths = g_slist_append(c_decoder_paths, g_strdup(path));
    return SRD_OK;
}

SRD_API void srd_c_decoder_paths_clear(void)
{
    g_slist_free_full(c_decoder_paths, g_free);
    c_decoder_paths = NULL;
}

static int srd_c_decoder_check_version(int dll_version)
{
    if (dll_version == SRD_C_DECODER_API_VERSION)
        return SRD_OK;
    if (dll_version >= SRD_C_DECODER_API_MIN_VERSION &&
        dll_version < SRD_C_DECODER_API_VERSION) {
        srd_info("C decoder DLL API version %d is compatible (current=%d, min=%d).",
            dll_version, SRD_C_DECODER_API_VERSION, SRD_C_DECODER_API_MIN_VERSION);
        return SRD_OK;
    }
    srd_warn("C decoder DLL API version %d is incompatible (current=%d, min=%d).",
        dll_version, SRD_C_DECODER_API_VERSION, SRD_C_DECODER_API_MIN_VERSION);
    return SRD_ERR;
}

static int srd_c_decoder_load_single(const char *full_path)
{
    if (!full_path)
        return SRD_ERR_ARG;

    struct srd_c_dll_entry *existing = srd_c_dll_registry_find_by_path(full_path);
    if (existing) {
        srd_dbg("C decoder '%s' already loaded, skipping.", full_path);
        return SRD_OK;
    }

#ifdef _WIN32
    HMODULE handle = LoadLibraryA(full_path);
    if (!handle) {
        srd_warn("Failed to load C decoder DLL '%s': error %lu",
            full_path, GetLastError());
        srd_c_dll_registry_add(full_path, NULL, 0, SRD_C_DLL_LOAD_FAILED, NULL, NULL);
        return SRD_ERR;
    }

    srd_c_decoder_api_version_func version_func = (srd_c_decoder_api_version_func)(void*)GetProcAddress(handle, "srd_c_decoder_api_version");
    srd_c_decoder_entry_func entry_func = (srd_c_decoder_entry_func)(void*)GetProcAddress(handle, "srd_c_decoder_entry");

    if (!entry_func) {
        srd_warn("C decoder DLL '%s' has no srd_c_decoder_entry symbol.", full_path);
        FreeLibrary(handle);
        srd_c_dll_registry_add(full_path, NULL, 0, SRD_C_DLL_ENTRY_MISSING, NULL, NULL);
        return SRD_ERR;
    }

    int dll_version = version_func ? version_func() : 0;
    if (srd_c_decoder_check_version(dll_version) != SRD_OK) {
        FreeLibrary(handle);
        srd_c_dll_registry_add(full_path, NULL, dll_version, SRD_C_DLL_VERSION_MISMATCH, NULL, NULL);
        return SRD_ERR;
    }
#else
    void *handle = dlopen(full_path, RTLD_LAZY);
    if (!handle) {
        srd_warn("Failed to load C decoder SO '%s': %s", full_path, dlerror());
        srd_c_dll_registry_add(full_path, NULL, 0, SRD_C_DLL_LOAD_FAILED, NULL, NULL);
        return SRD_ERR;
    }

    srd_c_decoder_api_version_func version_func = (srd_c_decoder_api_version_func)dlsym(handle, "srd_c_decoder_api_version");
    srd_c_decoder_entry_func entry_func = (srd_c_decoder_entry_func)dlsym(handle, "srd_c_decoder_entry");

    if (!entry_func) {
        srd_warn("C decoder SO '%s' has no srd_c_decoder_entry symbol.", full_path);
        dlclose(handle);
        srd_c_dll_registry_add(full_path, NULL, 0, SRD_C_DLL_ENTRY_MISSING, NULL, NULL);
        return SRD_ERR;
    }

    int dll_version = version_func ? version_func() : 0;
    if (srd_c_decoder_check_version(dll_version) != SRD_OK) {
        dlclose(handle);
        srd_c_dll_registry_add(full_path, NULL, dll_version, SRD_C_DLL_VERSION_MISMATCH, NULL, NULL);
        return SRD_ERR;
    }
#endif

    struct srd_c_decoder *dec = entry_func();
    if (dec) {
        srd_c_decoder_register(dec);
        srd_c_dll_registry_add(full_path, handle, dll_version, SRD_C_DLL_LOADED, dec->id, dec);
        srd_dbg("Loaded C decoder '%s' from %s.", dec->id, full_path);
    } else {
        srd_warn("C decoder DLL '%s' entry returned NULL.", full_path);
#ifdef _WIN32
        FreeLibrary(handle);
#else
        dlclose(handle);
#endif
        return SRD_ERR;
    }

    return SRD_OK;
}

SRD_API int srd_c_decoder_load(const char *dll_path)
{
    if (!dll_path)
        return SRD_ERR_ARG;
    if (!g_path_is_absolute(dll_path)) {
        srd_warn("srd_c_decoder_load: path must be absolute, got '%s'.", dll_path);
        return SRD_ERR_ARG;
    }
    return srd_c_decoder_load_single(dll_path);
}

SRD_API int srd_c_decoder_unload(const char *decoder_id)
{
    if (!decoder_id)
        return SRD_ERR_ARG;

    struct srd_c_dll_entry *entry = srd_c_dll_registry_find_by_id(decoder_id);
    if (!entry) {
        srd_warn("srd_c_decoder_unload: decoder '%s' not found in registry.", decoder_id);
        return SRD_ERR_ARG;
    }

    if (entry->status != SRD_C_DLL_LOADED || !entry->handle) {
        srd_warn("srd_c_decoder_unload: decoder '%s' is not in loaded state.", decoder_id);
        return SRD_ERR_ARG;
    }

    GSList *sl;
    for (sl = sessions; sl; sl = sl->next) {
        struct srd_session *sess = sl->data;
        GSList *dl;
        for (dl = sess->di_list; dl; dl = dl->next) {
            struct srd_decoder_inst *di = dl->data;
            if (di->is_c_inst && di->c_dec_inst &&
                g_strcmp0(di->c_dec_inst->id, decoder_id) == 0 &&
                di->decoder_state != 0) {
                srd_warn("srd_c_decoder_unload: decoder '%s' has active instances.", decoder_id);
                return SRD_ERR_ARG;
            }
        }
    }

    GSList *l;
    for (l = pd_list; l; l = l->next) {
        struct srd_decoder *d = l->data;
        if (d->is_c_decoder && d->c_dec &&
            g_strcmp0(d->c_dec->id, decoder_id) == 0) {
            pd_list = g_slist_remove(pd_list, d);
            break;
        }
    }

#ifdef _WIN32
    FreeLibrary((HMODULE)entry->handle);
    srd_dbg("Unloaded C decoder DLL '%s'.", entry->file_path);
#else
    dlclose(entry->handle);
    srd_dbg("Unloaded C decoder SO '%s'.", entry->file_path);
#endif

    srd_c_dll_registry_remove(decoder_id);
    return SRD_OK;
}

SRD_API const GSList *srd_c_dll_registry_get(void)
{
    return c_dll_registry;
}

SRD_API const struct srd_c_dll_entry *srd_c_dll_info_get(const char *decoder_id)
{
    return srd_c_dll_registry_find_by_id(decoder_id);
}

SRD_API int srd_c_decoder_load_all(void)
{
    GSList *search_paths_list = NULL, *l;
    const char* base_path;
    char* c_dec_path;

    for (l = c_decoder_paths; l; l = l->next) {
        search_paths_list = g_slist_append(search_paths_list, g_strdup((const char *)l->data));
    }

    for (l = searchpaths; l; l = l->next) {
        base_path = l->data;
        c_dec_path = g_build_filename(base_path, "c_decoders", NULL);
        search_paths_list = g_slist_append(search_paths_list, c_dec_path);
    }

    for (l = search_paths_list; l; l = l->next) {
        const char* dir_path = l->data;
        GDir* dir;
        const char* filename;

        dir = g_dir_open(dir_path, 0, NULL);
        if (!dir)
            continue;

        while ((filename = g_dir_read_name(dir)) != NULL) {
            const char* ext;
#ifdef _WIN32
            ext = strrchr(filename, '.');
            if (!ext || g_ascii_strcasecmp(ext, ".dll") != 0)
                continue;
#else
            ext = strrchr(filename, '.');
            if (!ext || strcmp(ext, ".so") != 0)
                continue;
#endif

            char* full_path = g_build_filename(dir_path, filename, NULL);
            srd_c_decoder_load_single(full_path);
            g_free(full_path);
        }

        g_dir_close(dir);
    }

    g_slist_free_full(search_paths_list, g_free);

    return SRD_OK;
}

/** @} */
