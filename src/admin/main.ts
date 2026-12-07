import { mount } from 'svelte';
import '../app/fonts.css';
import './admin.css';
import Admin from './Admin.svelte';

export default mount(Admin, { target: document.getElementById('admin')! });
